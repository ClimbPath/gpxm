use std::env;
use std::fs;
use std::path::Path;
use std::process;

use gpxm::{Gpxm, GpxmError, Header, Options, DEFAULT_LEVEL, HEADER_SIZE, VERSION_1, VERSION_2};

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  gpxm encode <input.gpx> [output.gpxm] [options]");
    eprintln!("  gpxm compress <input.gpx> [output.gpxm] [options]");
    eprintln!("  gpxm upgrade <input.gpxm> [output.gpxm] [--with-sensors] [--level <0-9>]");
    eprintln!("  gpxm decode <input.gpxm> <output.gpx>");
    eprintln!("  gpxm export <geojson|polyline|csv> <input.gpxm> [output]");
    eprintln!("  gpxm verify <input.gpxm>");
    eprintln!("  gpxm info <input.gpxm> [--json]");
}

fn default_output_path(input: &str, ext: &str) -> String {
    let p = Path::new(input);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
    match p.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => {
            parent.join(format!("{}.{}", stem, ext)).to_string_lossy().to_string()
        }
        _ => format!("{}.{}", stem, ext),
    }
}

fn parse_remove_list(raw: &str, opts: &mut Options) -> Result<(), GpxmError> {
    opts.clean = true;
    for item in raw.to_lowercase().split(',') {
        match item.trim() {
            "" => {}
            "heart-rate" | "hr" => opts.remove_heart_rate = true,
            "cadence" | "cad" => opts.remove_cadence = true,
            "power" => opts.remove_power = true,
            "temperature" | "temp" => opts.remove_temperature = true,
            "sensors" => opts.remove_sensors = true,
            "vendor" => opts.remove_vendor_metadata = true,
            other => {
                return Err(GpxmError::InvalidFormat(format!(
                    "unknown remove target: {}",
                    other
                )));
            }
        }
    }
    Ok(())
}

fn run(args: &[String]) -> Result<(), GpxmError> {
    if args.len() < 3 {
        print_usage();
        process::exit(1);
    }

    let client = Gpxm::default();
    let cmd = args[1].as_str();

    match cmd {
        "encode" | "compress" => {
            let mut pos = Vec::new();
            let mut version = VERSION_1;
            let mut with_sensors = false;
            let mut level = DEFAULT_LEVEL;
            let mut opts = Options::preserve();
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--v2" => version = VERSION_2,
                    "--with-sensors" => with_sensors = true,
                    "--preserve" => opts = Options::preserve(),
                    "--clean" => opts = Options::clean_default(),
                    "--strip-extensions" => opts = Options::strip_extensions(),
                    "--remove" => {
                        i += 1;
                        let list = args.get(i).ok_or_else(|| {
                            GpxmError::InvalidFormat("missing value for --remove".to_string())
                        })?;
                        parse_remove_list(list, &mut opts)?;
                    }
                    a if a.starts_with("--remove=") => {
                        parse_remove_list(&a[9..], &mut opts)?;
                    }
                    "--version" => {
                        i += 1;
                        let v: u8 = args.get(i).and_then(|s| s.parse().ok()).ok_or_else(|| {
                            GpxmError::InvalidFormat("format version must be 1 or 2".to_string())
                        })?;
                        version = v;
                    }
                    a if a.starts_with("--version=") => {
                        version = a[10..].parse().map_err(|_| {
                            GpxmError::InvalidFormat("format version must be 1 or 2".to_string())
                        })?;
                    }
                    "--level" => {
                        i += 1;
                        level = args.get(i).and_then(|s| s.parse().ok()).ok_or_else(|| {
                            GpxmError::InvalidFormat("compression level must be between 0 and 9".to_string())
                        })?;
                    }
                    a if a.starts_with("--level=") => {
                        level = a[8..].parse().map_err(|_| {
                            GpxmError::InvalidFormat("compression level must be between 0 and 9".to_string())
                        })?;
                    }
                    a if a.starts_with("--") => {
                        return Err(GpxmError::InvalidFormat(format!("unknown option: {}", a)));
                    }
                    _ => pos.push(args[i].clone()),
                }
                i += 1;
            }
            if version != VERSION_1 && version != VERSION_2 {
                return Err(GpxmError::InvalidFormat("format version must be 1 or 2".to_string()));
            }
            if pos.is_empty() {
                return Err(GpxmError::InvalidFormat("missing input GPX file path".to_string()));
            }
            let input_path = &pos[0];
            let output_path = pos.get(1).cloned().unwrap_or_else(|| default_output_path(input_path, "gpxm"));
            let data = fs::read(input_path).map_err(|e| GpxmError::Io(e.to_string()))?;
            let encoded = if version == VERSION_2 {
                client.encode_v2(&data, level, with_sensors)?
            } else {
                client.encode(&data, level, &opts)?
            };
            fs::write(&output_path, &encoded).map_err(|e| GpxmError::Io(e.to_string()))?;
            let header = Header::from_binary(&encoded)?;
            let total = header.compressed_size as usize + HEADER_SIZE;
            let ratio = if header.original_size > 0 {
                (header.compressed_size as f64 / header.original_size as f64) * 100.0
            } else {
                0.0
            };
            println!(
                "Encoded v{}: {} bytes -> {} bytes ({:.1}%, flags: 0x{:02X}, crc32: {:08X})",
                header.version, header.original_size, total, ratio, header.flags, header.checksum
            );
        }
        "upgrade" => {
            let mut pos = Vec::new();
            let mut with_sensors = false;
            let mut level = DEFAULT_LEVEL;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--with-sensors" => with_sensors = true,
                    "--level" => {
                        i += 1;
                        level = args.get(i).and_then(|s| s.parse().ok()).ok_or_else(|| {
                            GpxmError::InvalidFormat("compression level must be between 0 and 9".to_string())
                        })?;
                    }
                    _ => pos.push(args[i].clone()),
                }
                i += 1;
            }
            if pos.is_empty() {
                return Err(GpxmError::InvalidFormat("missing input GPXM file path".to_string()));
            }
            let input_path = &pos[0];
            let output_path = pos.get(1).cloned().unwrap_or_else(|| default_output_path(input_path, "v2.gpxm"));
            let data = fs::read(input_path).map_err(|e| GpxmError::Io(e.to_string()))?;
            let upgraded = client.upgrade(&data, level, with_sensors)?;
            fs::write(&output_path, &upgraded).map_err(|e| GpxmError::Io(e.to_string()))?;
            let header = Header::from_binary(&upgraded)?;
            println!(
                "Upgraded to v{}: {} bytes -> {} bytes (flags: 0x{:02X}, crc32: {:08X})",
                header.version,
                header.original_size,
                header.compressed_size as usize + HEADER_SIZE,
                header.flags,
                header.checksum
            );
        }
        "decode" => {
            if args.len() < 4 {
                print_usage();
                process::exit(1);
            }
            let data = fs::read(&args[2]).map_err(|e| GpxmError::Io(e.to_string()))?;
            let header = Header::from_binary(&data)?;
            let decoded = client.decode(&data)?;
            fs::write(&args[3], decoded).map_err(|e| GpxmError::Io(e.to_string()))?;
            println!("Decoded v{} -> {} (crc32: {:08X})", header.version, args[3], header.checksum);
        }
        "export" => {
            if args.len() < 4 {
                print_usage();
                process::exit(1);
            }
            let fmt = args[2].to_lowercase();
            let input_path = &args[3];
            let ext = if fmt == "polyline" { "txt" } else { fmt.as_str() };
            let output_path = args.get(4).cloned().unwrap_or_else(|| default_output_path(input_path, ext));
            let data = fs::read(input_path).map_err(|e| GpxmError::Io(e.to_string()))?;
            let content = match fmt.as_str() {
                "geojson" => client.to_geojson(&data)?,
                "polyline" => client.to_polyline(&data)?,
                "csv" => client.to_csv(&data)?,
                _ => return Err(GpxmError::InvalidFormat(format!("unsupported export format: {}", fmt))),
            };
            fs::write(&output_path, content).map_err(|e| GpxmError::Io(e.to_string()))?;
            println!("Exported {} -> {}", fmt, output_path);
        }
        "verify" => {
            let data = fs::read(&args[2]).map_err(|e| GpxmError::Io(e.to_string()))?;
            let header = client.verify(&data)?;
            println!(
                "OK (v{}, {} bytes, crc32: {:08X})",
                header.version,
                header.compressed_size as usize + HEADER_SIZE,
                header.checksum
            );
        }
        "info" => {
            let as_json = args[3..].iter().any(|a| a == "--json");
            let data = fs::read(&args[2]).map_err(|e| GpxmError::Io(e.to_string()))?;
            let header = client.inspect(&data)?;
            if as_json {
                println!(
                    "{{\n  \"version\": {},\n  \"flags\": \"0x{:02X}\",\n  \"originalSize\": {},\n  \"compressedSize\": {},\n  \"totalSize\": {},\n  \"crc32\": \"{:08X}\"\n}}",
                    header.version,
                    header.flags,
                    header.original_size,
                    header.compressed_size,
                    header.compressed_size as usize + HEADER_SIZE,
                    header.checksum
                );
            } else {
                println!("Version:         {}", header.version);
                println!("Flags:           0x{:02X}", header.flags);
                println!("Original Size:   {} bytes", header.original_size);
                println!("Compressed Size: {} bytes", header.compressed_size);
                println!("Total Size:      {} bytes", header.compressed_size as usize + HEADER_SIZE);
                println!("CRC-32:          {:08X}", header.checksum);
            }
        }
        _ => {
            print_usage();
            process::exit(1);
        }
    }

    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if let Err(err) = run(&args) {
        eprintln!("Error: {}", err);
        process::exit(1);
    }
}