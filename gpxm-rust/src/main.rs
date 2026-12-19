use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use gpxm::{
    Gpxm, GpxmError, Header, Options, Result, DEFAULT_LEVEL, HEADER_SIZE, VERSION_1, VERSION_2,
};

struct EncodingArgs {
    pos: Vec<String>,
    version: u8,
    level: u32,
    opts: Options,
    recursive: bool,
    overwrite: bool,
}

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  gpxm encode <input.gpx|dir> [output.gpxm|dir] [options]");
    eprintln!("  gpxm compress <input.gpx|dir> [output.gpxm|dir] [options]");
    eprintln!("  gpxm upgrade <input.gpxm|dir> [output.gpxm|dir] [options]");
    eprintln!("  gpxm decode <input.gpxm|dir> <output.gpx|dir> [--recursive] [--overwrite]");
    eprintln!("  gpxm export <geojson|polyline|csv> <input.gpxm|dir> [output|dir] [--recursive] [--overwrite]");
    eprintln!("  gpxm verify <input.gpxm|dir> [--recursive]");
    eprintln!("  gpxm stats <input.gpxm> [--json]");
    eprintln!("  gpxm info <input.gpxm> [--json]");
    eprintln!("  gpxm version [--json]");
    eprintln!();
    eprintln!("Options:");
    eprintln!("  --v2 | --version <1|2>   Select GPXM format version");
    eprintln!("  --preserve               Keep all XML data in v1.0");
    eprintln!("  --clean                  Remove sensor extensions");
    eprintln!("  --minimal                Drop sensors, elevation and time");
    eprintln!("  --strip-extensions       Drop all <extensions> blocks");
    eprintln!("  --with-sensors           Keep sensors in v2.0");
    eprintln!("  --no-ele                 Omit elevation column in v2.0");
    eprintln!("  --no-time                Omit timestamp column in v2.0");
    eprintln!("  --remove <list>          Comma list: hr,cad,power,atemp,sensors,vendor,ele,time");
    eprintln!("  --keep-sensors <list>    Comma list: hr,cad,power,atemp");
    eprintln!("  --level <0-9>            DEFLATE compression level");
    eprintln!("  -r, --recursive          Process subdirectories");
    eprintln!("  --overwrite              Overwrite existing output files");
    eprintln!("  --json                   JSON output for info, stats, version");
}

fn default_output_path(input: &Path, ext: &str) -> PathBuf {
    let mut out = input.to_path_buf();
    out.set_extension(ext.trim_start_matches('.'));
    out
}

fn collect_files(dir: &Path, ext: &str, recursive: bool, out: &mut Vec<PathBuf>) -> Result<()> {
    let target = ext.trim_start_matches('.').to_ascii_lowercase();
    let entries = fs::read_dir(dir)
        .map_err(|e| GpxmError::Io(format!("Failed to read directory {}: {e}", dir.display())))?;

    for entry in entries {
        let entry = entry
            .map_err(|e| GpxmError::Io(format!("Failed to read entry in {}: {e}", dir.display())))?;
        let path = entry.path();
        if path.is_dir() {
            if recursive {
                collect_files(&path, ext, true, out)?;
            }
        } else if path.is_file() {
            let matches = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case(&target))
                .unwrap_or(false);
            if matches {
                out.push(path);
            }
        }
    }
    Ok(())
}

fn map_batch_output(input_file: &Path, input_root: &Path, output_root: &Path, new_ext: &str) -> PathBuf {
    let rel = input_file.strip_prefix(input_root).unwrap_or(input_file);
    let mut target = output_root.join(rel);
    target.set_extension(new_ext.trim_start_matches('.'));
    target
}

fn write_bytes(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                GpxmError::Io(format!("Failed to create directory {}: {e}", parent.display()))
            })?;
        }
    }
    fs::write(path, data)
        .map_err(|e| GpxmError::Io(format!("Failed to write file {}: {e}", path.display())))
}

fn read_bytes(path: &Path) -> Result<Vec<u8>> {
    fs::read(path)
        .map_err(|e| GpxmError::Io(format!("Failed to read file {}: {e}", path.display())))
}

fn format_summary(ok: usize, skipped: usize, failed: usize, in_bytes: u64, out_bytes: u64) -> String {
    let saving = if in_bytes > 0 {
        (1.0 - (out_bytes as f64 / in_bytes as f64)) * 100.0
    } else {
        0.0
    };
    format!(
        "Done: {ok} processed, {skipped} skipped, {failed} failed | {in_bytes} bytes -> {out_bytes} bytes ({saving:.1}% saved)"
    )
}

fn parse_encoding_flags(args: &[String]) -> Result<EncodingArgs> {
    let mut parsed = EncodingArgs {
        pos: Vec::new(),
        version: VERSION_1,
        level: DEFAULT_LEVEL,
        opts: Options::preserve(),
        recursive: false,
        overwrite: false,
    };

    let mut i = 0usize;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--v2" {
            parsed.version = VERSION_2;
        } else if a == "--preserve" {
            parsed.opts = Options::preserve();
        } else if a == "--clean" {
            parsed.opts = Options::clean_default();
        } else if a == "--minimal" {
            parsed.opts = Options::minimal();
        } else if a == "--strip-extensions" {
            parsed.opts = Options::strip_extensions();
        } else if a == "--with-sensors" {
            parsed.opts.include_sensors = true;
            parsed.opts.remove_heart_rate = false;
            parsed.opts.remove_cadence = false;
            parsed.opts.remove_power = false;
            parsed.opts.remove_temperature = false;
            parsed.opts.remove_sensors = false;
        } else if a == "--no-ele" {
            parsed.opts.include_ele = false;
        } else if a == "--no-time" {
            parsed.opts.include_time = false;
        } else if a == "-r" || a == "--recursive" {
            parsed.recursive = true;
        } else if a == "--overwrite" {
            parsed.overwrite = true;
        } else if a == "--remove" {
            i += 1;
            let val = args
                .get(i)
                .ok_or_else(|| GpxmError::InvalidFormat("Missing value for --remove.".to_string()))?;
            parsed.opts.apply_remove_list(val)?;
        } else if let Some(val) = a.strip_prefix("--remove=") {
            parsed.opts.apply_remove_list(val)?;
        } else if a == "--keep-sensors" {
            i += 1;
            let val = args.get(i).ok_or_else(|| {
                GpxmError::InvalidFormat("Missing value for --keep-sensors.".to_string())
            })?;
            parsed.opts.apply_keep_sensors(val)?;
        } else if let Some(val) = a.strip_prefix("--keep-sensors=") {
            parsed.opts.apply_keep_sensors(val)?;
        } else if a == "--version" {
            i += 1;
            let val = args.get(i).ok_or_else(|| {
                GpxmError::InvalidFormat("Format version must be 1 or 2.".to_string())
            })?;
            parsed.version = parse_version(val)?;
        } else if let Some(val) = a.strip_prefix("--version=") {
            parsed.version = parse_version(val)?;
        } else if a == "--level" {
            i += 1;
            let val = args.get(i).ok_or_else(|| {
                GpxmError::InvalidFormat("Compression level must be between 0 and 9.".to_string())
            })?;
            parsed.level = parse_level(val)?;
        } else if let Some(val) = a.strip_prefix("--level=") {
            parsed.level = parse_level(val)?;
        } else if a.starts_with('-') {
            return Err(GpxmError::InvalidFormat(format!("Unknown option: {a}")));
        } else {
            parsed.pos.push(args[i].clone());
        }
        i += 1;
    }

    Ok(parsed)
}

fn parse_version(s: &str) -> Result<u8> {
    match s.parse::<u8>() {
        Ok(VERSION_1) => Ok(VERSION_1),
        Ok(VERSION_2) => Ok(VERSION_2),
        _ => Err(GpxmError::InvalidFormat(
            "Format version must be 1 or 2.".to_string(),
        )),
    }
}

fn parse_level(s: &str) -> Result<u32> {
    match s.parse::<u32>() {
        Ok(lvl) if lvl <= 9 => Ok(lvl),
        _ => Err(GpxmError::InvalidFormat(
            "Compression level must be between 0 and 9.".to_string(),
        )),
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn run() -> Result<i32> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print_usage();
        return Ok(1);
    }

    let cmd = args[0].as_str();
    let client = Gpxm::default();

    if cmd == "version" || cmd == "--version" || cmd == "-V" {
        let as_json = args[1..].iter().any(|a| a == "--json");
        let info = Gpxm::version_info();
        if as_json {
            println!("{{");
            println!("  \"name\": \"{}\",", info.name);
            println!("  \"version\": \"{}\",", info.version);
            println!("  \"implementation\": \"{}\",", info.implementation);
            println!("  \"runtime\": \"{}\",", json_escape(&info.runtime));
            println!("  \"formats\": [\"1.0\", \"2.0\"]");
            println!("}}");
        } else {
            println!(
                "{} {} ({}, {})",
                info.name, info.version, info.implementation, info.runtime
            );
            println!("Formats: {}", info.formats.join(", "));
        }
        return Ok(0);
    }

    if args.len() < 2 {
        print_usage();
        return Ok(1);
    }

    match cmd {
        "encode" | "compress" => {
            let parsed = parse_encoding_flags(&args[1..])?;
            if parsed.pos.is_empty() {
                return Err(GpxmError::InvalidFormat(
                    "Missing input GPX file or directory.".to_string(),
                ));
            }
            let input = Path::new(&parsed.pos[0]);

            if input.is_dir() {
                let output_root = parsed
                    .pos
                    .get(1)
                    .map(PathBuf::from)
                    .unwrap_or_else(|| input.to_path_buf());
                let mut files = Vec::new();
                collect_files(input, "gpx", parsed.recursive, &mut files)?;
                files.sort();

                let mut ok = 0usize;
                let mut skipped = 0usize;
                let mut failed = 0usize;
                let mut in_bytes = 0u64;
                let mut out_bytes = 0u64;

                for file in files {
                    let target = map_batch_output(&file, input, &output_root, "gpxm");
                    if target.exists() && !parsed.overwrite {
                        skipped += 1;
                        continue;
                    }
                    let res = (|| -> Result<(u64, u64)> {
                        let raw = read_bytes(&file)?;
                        let encoded = if parsed.version == VERSION_2 {
                            client.encode_v2_with_options(&raw, parsed.level, &parsed.opts)?
                        } else {
                            client.encode(&raw, parsed.level)?
                        };
                        write_bytes(&target, &encoded)?;
                        Ok((raw.len() as u64, encoded.len() as u64))
                    })();
                    match res {
                        Ok((i, o)) => {
                            in_bytes += i;
                            out_bytes += o;
                            ok += 1;
                        }
                        Err(e) => {
                            failed += 1;
                            eprintln!("Failed: {} ({e})", file.display());
                        }
                    }
                }
                println!("{}", format_summary(ok, skipped, failed, in_bytes, out_bytes));
                return Ok(if failed > 0 { 1 } else { 0 });
            }

            let output = parsed
                .pos
                .get(1)
                .map(PathBuf::from)
                .unwrap_or_else(|| default_output_path(input, "gpxm"));
            if output.exists() && !parsed.overwrite && parsed.pos.len() > 1 {
                println!("Skipped existing file: {}", output.display());
                return Ok(0);
            }
            let raw = read_bytes(input)?;
            let encoded = if parsed.version == VERSION_2 {
                client.encode_v2_with_options(&raw, parsed.level, &parsed.opts)?
            } else {
                client.encode(&raw, parsed.level)?
            };
            write_bytes(&output, &encoded)?;
            let header = Header::from_binary(&encoded)?;
            let total = header.compressed_size + HEADER_SIZE as u32;
            let ratio = if !raw.is_empty() {
                (total as f64 / raw.len() as f64) * 100.0
            } else {
                0.0
            };
            println!(
                "Encoded v{}: {} bytes -> {} bytes ({ratio:.1}%, flags: 0x{:02X}, crc32: {:08X})",
                header.version,
                raw.len(),
                total,
                header.flags,
                header.checksum
            );
            Ok(0)
        }

        "upgrade" => {
            let parsed = parse_encoding_flags(&args[1..])?;
            if parsed.pos.is_empty() {
                return Err(GpxmError::InvalidFormat(
                    "Missing input GPXM file or directory.".to_string(),
                ));
            }
            let input = Path::new(&parsed.pos[0]);

            if input.is_dir() {
                let output_root = parsed
                    .pos
                    .get(1)
                    .map(PathBuf::from)
                    .unwrap_or_else(|| input.to_path_buf());
                let mut files = Vec::new();
                collect_files(input, "gpxm", parsed.recursive, &mut files)?;
                files.sort();

                let mut ok = 0usize;
                let mut skipped = 0usize;
                let mut failed = 0usize;
                let mut in_bytes = 0u64;
                let mut out_bytes = 0u64;

                for file in files {
                    let target = if parsed.pos.len() > 1 {
                        map_batch_output(&file, input, &output_root, "gpxm")
                    } else {
                        default_output_path(&file, "v2.gpxm")
                    };
                    if target.exists() && !parsed.overwrite {
                        skipped += 1;
                        continue;
                    }
                    let res = (|| -> Result<(u64, u64)> {
                        let raw = read_bytes(&file)?;
                        let upgraded =
                            client.upgrade_with_options(&raw, parsed.level, &parsed.opts)?;
                        write_bytes(&target, &upgraded)?;
                        Ok((raw.len() as u64, upgraded.len() as u64))
                    })();
                    match res {
                        Ok((i, o)) => {
                            in_bytes += i;
                            out_bytes += o;
                            ok += 1;
                        }
                        Err(e) => {
                            failed += 1;
                            eprintln!("Failed: {} ({e})", file.display());
                        }
                    }
                }
                println!("{}", format_summary(ok, skipped, failed, in_bytes, out_bytes));
                return Ok(if failed > 0 { 1 } else { 0 });
            }

            let output = parsed
                .pos
                .get(1)
                .map(PathBuf::from)
                .unwrap_or_else(|| default_output_path(input, "v2.gpxm"));
            let raw = read_bytes(input)?;
            let upgraded = client.upgrade_with_options(&raw, parsed.level, &parsed.opts)?;
            write_bytes(&output, &upgraded)?;
            let header = Header::from_binary(&upgraded)?;
            println!(
                "Upgraded to v{}: {} bytes -> {} bytes (flags: 0x{:02X}, crc32: {:08X})",
                header.version,
                raw.len(),
                upgraded.len(),
                header.flags,
                header.checksum
            );
            Ok(0)
        }

        "decode" => {
            let recursive = args[1..].iter().any(|a| a == "-r" || a == "--recursive");
            let overwrite = args[1..].iter().any(|a| a == "--overwrite");
            let pos: Vec<&String> = args[1..].iter().filter(|a| !a.starts_with('-')).collect();
            if pos.len() < 2 {
                print_usage();
                return Ok(1);
            }
            let input = Path::new(pos[0]);
            let output = Path::new(pos[1]);

            if input.is_dir() {
                let mut files = Vec::new();
                collect_files(input, "gpxm", recursive, &mut files)?;
                files.sort();
                let mut ok = 0usize;
                let mut skipped = 0usize;
                let mut failed = 0usize;
                let mut in_bytes = 0u64;
                let mut out_bytes = 0u64;

                for file in files {
                    let target = map_batch_output(&file, input, output, "gpx");
                    if target.exists() && !overwrite {
                        skipped += 1;
                        continue;
                    }
                    match read_bytes(&file).and_then(|raw| {
                        let dec = client.decode(&raw)?;
                        write_bytes(&target, &dec)?;
                        Ok((raw.len() as u64, dec.len() as u64))
                    }) {
                        Ok((i, o)) => {
                            in_bytes += i;
                            out_bytes += o;
                            ok += 1;
                        }
                        Err(e) => {
                            failed += 1;
                            eprintln!("Failed: {} ({e})", file.display());
                        }
                    }
                }
                println!("{}", format_summary(ok, skipped, failed, in_bytes, out_bytes));
                return Ok(if failed > 0 { 1 } else { 0 });
            }

            let raw = read_bytes(input)?;
            let header = Header::from_binary(&raw)?;
            let decoded = client.decode(&raw)?;
            write_bytes(output, &decoded)?;
            println!(
                "Decoded v{} -> {} (crc32: {:08X})",
                header.version,
                output.display(),
                header.checksum
            );
            Ok(0)
        }

        "export" => {
            let recursive = args[1..].iter().any(|a| a == "-r" || a == "--recursive");
            let overwrite = args[1..].iter().any(|a| a == "--overwrite");
            let pos: Vec<&String> = args[1..].iter().filter(|a| !a.starts_with('-')).collect();
            if pos.len() < 2 {
                print_usage();
                return Ok(1);
            }
            let fmt = pos[0].to_ascii_lowercase();
            let input = Path::new(pos[1]);
            let ext = if fmt == "polyline" { "txt" } else { fmt.as_str() };
            if !matches!(fmt.as_str(), "geojson" | "polyline" | "csv") {
                return Err(GpxmError::InvalidFormat(format!(
                    "Unsupported export format: {fmt}"
                )));
            }

            let run_export = |raw: &[u8]| -> Result<String> {
                match fmt.as_str() {
                    "geojson" => client.to_geojson(raw),
                    "polyline" => client.to_polyline(raw),
                    _ => client.to_csv(raw),
                }
            };

            if input.is_dir() {
                let output_root = pos
                    .get(2)
                    .map(|s| PathBuf::from(s.as_str()))
                    .unwrap_or_else(|| input.to_path_buf());
                let mut files = Vec::new();
                collect_files(input, "gpxm", recursive, &mut files)?;
                files.sort();
                let mut ok = 0usize;
                let mut skipped = 0usize;
                let mut failed = 0usize;
                let mut in_bytes = 0u64;
                let mut out_bytes = 0u64;

                for file in files {
                    let target = map_batch_output(&file, input, &output_root, ext);
                    if target.exists() && !overwrite {
                        skipped += 1;
                        continue;
                    }
                    match read_bytes(&file).and_then(|raw| {
                        let content = run_export(&raw)?;
                        let bytes = content.into_bytes();
                        write_bytes(&target, &bytes)?;
                        Ok((raw.len() as u64, bytes.len() as u64))
                    }) {
                        Ok((i, o)) => {
                            in_bytes += i;
                            out_bytes += o;
                            ok += 1;
                        }
                        Err(e) => {
                            failed += 1;
                            eprintln!("Failed: {} ({e})", file.display());
                        }
                    }
                }
                println!("{}", format_summary(ok, skipped, failed, in_bytes, out_bytes));
                return Ok(if failed > 0 { 1 } else { 0 });
            }

            let output = pos
                .get(2)
                .map(|s| PathBuf::from(s.as_str()))
                .unwrap_or_else(|| default_output_path(input, ext));
            let raw = read_bytes(input)?;
            let content = run_export(&raw)?;
            write_bytes(&output, content.as_bytes())?;
            println!("Exported {fmt} -> {}", output.display());
            Ok(0)
        }

        "verify" => {
            let recursive = args[1..].iter().any(|a| a == "-r" || a == "--recursive");
            let input = Path::new(&args[1]);
            if input.is_dir() {
                let mut files = Vec::new();
                collect_files(input, "gpxm", recursive, &mut files)?;
                files.sort();
                let mut ok = 0usize;
                let mut failed = 0usize;
                for file in files {
                    match read_bytes(&file).and_then(|raw| client.verify(&raw)) {
                        Ok(_) => ok += 1,
                        Err(e) => {
                            failed += 1;
                            eprintln!("FAILED: {} ({e})", file.display());
                        }
                    }
                }
                println!("Verified: {ok} ok, {failed} failed");
                return Ok(if failed > 0 { 1 } else { 0 });
            }
            let raw = read_bytes(input)?;
            let header = client.verify(&raw)?;
            println!(
                "OK (v{}, {} bytes, crc32: {:08X})",
                header.version,
                header.compressed_size + HEADER_SIZE as u32,
                header.checksum
            );
            Ok(0)
        }

        "stats" => {
            let as_json = args[2..].iter().any(|a| a == "--json");
            let raw = read_bytes(Path::new(&args[1]))?;
            let stats = client.stats(&raw)?;
            if as_json {
                println!("{{");
                println!("  \"version\": {},", stats.version);
                println!("  \"flags\": \"{}\",", stats.flags);
                println!("  \"originalSize\": {},", stats.original_size);
                println!("  \"compressedSize\": {},", stats.compressed_size);
                println!("  \"totalSize\": {},", stats.total_size);
                println!("  \"crc32\": \"{}\",", stats.crc32);
                println!("  \"creator\": \"{}\",", json_escape(&stats.creator));
                println!("  \"name\": \"{}\",", json_escape(&stats.name));
                println!("  \"type\": \"{}\",", json_escape(&stats.track_type));
                println!("  \"points\": {},", stats.points);
                println!("  \"distanceKm\": {},", stats.distance_km);
                match &stats.bounds {
                    Some(b) => println!(
                        "  \"bounds\": {{ \"minLat\": {}, \"maxLat\": {}, \"minLon\": {}, \"maxLon\": {} }},",
                        b.min_lat, b.max_lat, b.min_lon, b.max_lon
                    ),
                    None => println!("  \"bounds\": null,"),
                }
                match &stats.elevation {
                    Some(e) => println!(
                        "  \"elevation\": {{ \"min\": {}, \"max\": {}, \"gain\": {}, \"loss\": {} }},",
                        e.min, e.max, e.gain, e.loss
                    ),
                    None => println!("  \"elevation\": null,"),
                }
                match &stats.time {
                    Some(t) => println!(
                        "  \"time\": {{ \"start\": \"{}\", \"end\": \"{}\", \"durationSeconds\": {} }},",
                        t.start, t.end, t.duration_seconds
                    ),
                    None => println!("  \"time\": null,"),
                }
                if stats.sensors.is_empty() {
                    println!("  \"sensors\": {{}}");
                } else {
                    println!("  \"sensors\": {{");
                    let total_s = stats.sensors.len();
                    for (idx, (k, v)) in stats.sensors.iter().enumerate() {
                        let comma = if idx + 1 < total_s { "," } else { "" };
                        println!(
                            "    \"{}\": {{ \"min\": {}, \"max\": {}, \"avg\": {} }}{}",
                            k, v.min, v.max, v.avg, comma
                        );
                    }
                    println!("  }}");
                }
                println!("}}");
            } else {
                println!("Version:   {} (flags: {})", stats.version, stats.flags);
                if !stats.name.is_empty() {
                    println!("Name:      {}", stats.name);
                }
                if !stats.track_type.is_empty() {
                    println!("Type:      {}", stats.track_type);
                }
                println!("Points:    {}", stats.points);
                println!("Distance:  {:.3} km", stats.distance_km);
                if let Some(ref e) = stats.elevation {
                    println!(
                        "Elevation: min {:.1} m, max {:.1} m, +{:.1} m / -{:.1} m",
                        e.min, e.max, e.gain, e.loss
                    );
                }
                if let Some(ref t) = stats.time {
                    println!("Time:      {} -> {} ({} s)", t.start, t.end, t.duration_seconds);
                }
                if !stats.sensors.is_empty() {
                    let keys: Vec<&str> = stats.sensors.keys().map(String::as_str).collect();
                    println!("Sensors:   {}", keys.join(", "));
                }
                println!("Size:      {} bytes (CRC-32: {})", stats.total_size, stats.crc32);
            }
            Ok(0)
        }

        "info" => {
            let as_json = args[2..].iter().any(|a| a == "--json");
            let raw = read_bytes(Path::new(&args[1]))?;
            let header = client.inspect(&raw)?;
            let total = header.compressed_size + HEADER_SIZE as u32;
            if as_json {
                println!("{{");
                println!("  \"version\": {},", header.version);
                println!("  \"flags\": \"0x{:02X}\",", header.flags);
                println!("  \"originalSize\": {},", header.original_size);
                println!("  \"compressedSize\": {},", header.compressed_size);
                println!("  \"totalSize\": {},", total);
                println!("  \"crc32\": \"{:08X}\"", header.checksum);
                println!("}}");
            } else {
                println!("Version:         {}", header.version);
                println!("Flags:           0x{:02X}", header.flags);
                println!("Original Size:   {} bytes", header.original_size);
                println!("Compressed Size: {} bytes", header.compressed_size);
                println!("Total Size:      {} bytes", total);
                println!("CRC-32:          {:08X}", header.checksum);
            }
            Ok(0)
        }

        _ => {
            print_usage();
            Ok(1)
        }
    }
}

fn main() {
    match run() {
        Ok(code) => process::exit(code),
        Err(e) => {
            eprintln!("Error: {e}");
            process::exit(1);
        }
    }
}