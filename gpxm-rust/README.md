# GPXM for Rust

Fast native Rust implementation (library and CLI) of the GPXM 1.0 and 2.0 binary container formats.

- Minimal dependencies (`flate2` only for raw DEFLATE)
- Pure Rust CRC-32, LEB128 varint, ZigZag, XML parser/serializer, and exporters
- Bounded decompression to protect against decompression bombs
- Backward-compatible support for GPXM 1.0 (`preserve` mode) and GPXM 2.0 (columnar delta encoding)
- Granular v2.0 column & sensor filtering (`--minimal`, `--no-ele`, `--no-time`, `--with-sensors`, `--keep-sensors`, `--remove`)
- Batch directory processing (`--recursive`, `--overwrite`) for `encode`, `compress`, `upgrade`, `decode`, `export`, and `verify`
- Track statistics (`stats`) and version reporting (`version` / `--version` / `-V`)
- Direct export to GeoJSON, Encoded Polyline, and CSV

## Requirements

- Rust `1.70+` (Edition `2021`) and Cargo

## Structure

```text
gpxm-rust/
├── src/
│   ├── lib.rs
│   ├── main.rs
│   ├── encoder.rs
│   ├── decoder.rs
│   ├── header.rs
│   ├── checksum.rs
│   ├── options.rs
│   ├── varint.rs
│   ├── delta.rs
│   ├── exporter.rs
│   └── error.rs
├── Cargo.toml
├── Cargo.lock
└── README.md
```

## Format Versions

| Feature | GPXM 1.0 (default) | GPXM 2.0 (`--v2`) |
| :--- | :--- | :--- |
| Header | 18 bytes (`version = 0x01`, `flags = 0x00`) | 18 bytes (`version = 0x02`, bitfield `flags`) |
| Payload | Raw XML bytes (compressed with raw DEFLATE) | Columnar (SoA) Delta + ZigZag + Varint (compressed with raw DEFLATE) |
| Byte-for-byte XML restoration | Yes | No (rebuilds valid GPX 1.1 XML from numeric columns) |
| Optional elevation / time | Preserved in raw XML | Controlled via `--no-ele`, `--no-time`, `--minimal`, or `Options` |
| Optional sensor data | Preserved in raw XML | Included via `--with-sensors` or filtered via `--keep-sensors` / `--remove` |
| Automatic detection on decode | Yes | Yes |

### GPXM 2.0 Header Flags

- `0x01` (`FLAG_DELTA`): Delta-encoded binary payload
- `0x02` (`FLAG_ELE`): Includes elevation column (`ele`)
- `0x04` (`FLAG_TIME`): Includes timestamp column (`time`)
- `0x08` (`FLAG_SENSORS`): Includes sensor columns (`hr`, `cad`, `power`, `atemp`)

## Library Usage

```rust
use std::fs;
use gpxm::{Gpxm, Options, DEFAULT_LEVEL};

fn main() -> gpxm::Result<()> {
    let client = Gpxm::default();
    let gpx = fs::read("input.gpx").expect("failed to read input");

    let v1 = client.encode(&gpx, DEFAULT_LEVEL)?;
    let v2 = client.encode_v2(&gpx, DEFAULT_LEVEL, false)?;
    let v2_min = client.encode_v2_with_options(&gpx, DEFAULT_LEVEL, &Options::minimal())?;

    let mut custom = Options::preserve();
    custom.apply_keep_sensors("hr,power")?;
    custom.include_time = false;
    let v2_custom = client.encode_v2_with_options(&gpx, DEFAULT_LEVEL, &custom)?;

    let upgraded = client.upgrade_with_options(&v1, DEFAULT_LEVEL, &Options::with_sensors())?;

    let header = client.verify(&v2)?;
    println!("Verified v{}, CRC-32: {:08X}", header.version, header.checksum);

    let stats = client.stats(&v2_custom)?;
    println!("Points: {}, Distance: {:.3} km", stats.points, stats.distance_km);

    let info = Gpxm::version_info();
    println!("{} {} ({})", info.name, info.version, info.runtime);

    let geojson = client.to_geojson(&v2)?;
    let polyline = client.to_polyline(&v2)?;
    let csv = client.to_csv(&v2)?;
    let restored = client.decode(&upgraded)?;

    fs::write("output_min.gpxm", v2_min).expect("failed to write minimal gpxm");
    fs::write("output.geojson", geojson).expect("failed to write geojson");
    fs::write("output.txt", polyline).expect("failed to write polyline");
    fs::write("output.csv", csv).expect("failed to write csv");
    fs::write("restored.gpx", restored).expect("failed to write gpx");

    Ok(())
}
```

`DEFAULT_MAX_OUTPUT_SIZE` is `67_108_864` bytes (64 MiB), and `DEFAULT_LEVEL` is `6` (valid range: `0`–`9`).

## CLI Usage

Build in release mode:

```bash
cd gpxm-rust
cargo build --release
```

The compiled binary is available at `target/release/gpxm` (or `target\release\gpxm.exe` on Windows).

Commands:

```bash
./target/release/gpxm encode <input.gpx|dir> [output.gpxm|dir] [options]
./target/release/gpxm compress <input.gpx|dir> [output.gpxm|dir] [options]
./target/release/gpxm upgrade <input.gpxm|dir> [output.gpxm|dir] [options]
./target/release/gpxm decode <input.gpxm|dir> <output.gpx|dir> [--recursive] [--overwrite]
./target/release/gpxm export <geojson|polyline|csv> <input.gpxm|dir> [output|dir] [--recursive] [--overwrite]
./target/release/gpxm verify <input.gpxm|dir> [--recursive]
./target/release/gpxm stats <input.gpxm> [--json]
./target/release/gpxm info <input.gpxm> [--json]
./target/release/gpxm version [--json]
```

If `[output.gpxm]` is omitted for `encode` or `compress`, the output file is written next to the input file with the `.gpxm` extension. For `upgrade`, the default extension is `.v2.gpxm`. For `export`, the default extension matches the format (`.geojson`, `.csv`, or `.txt` for `polyline`).

When a directory is passed as input, the CLI runs in **batch mode** and prints a summary (processed, skipped, failed, and total byte savings). Existing output files are skipped unless `--overwrite` is provided.

### Options

- `--v2`: Encode using GPXM 2.0 delta binary format
- `--version <1|2>`: Select format version (default: `1`)
- `--preserve`: Keep all original GPX bytes (v1 default)
- `--clean`: Remove sensor extensions
- `--minimal`: Drop sensors, elevation (`ele`), and timestamps (`time`) for maximum compression
- `--strip-extensions`: Remove all GPX `<extensions>` elements
- `--with-sensors`: Include sensor columns (`hr`, `cad`, `power`, `atemp`) in GPXM 2.0
- `--no-ele`: Omit elevation column (`ele`) in GPXM 2.0
- `--no-time`: Omit timestamp column (`time`) in GPXM 2.0
- `--remove <list>`: Comma-separated custom list of targets: `heart-rate` (`hr`), `cadence` (`cad`), `power`, `temperature` (`temp`, `atemp`), `sensors`, `vendor`, `ele`, `time`
- `--keep-sensors <list>`: Keep only the specified sensors in GPXM 2.0: `hr`, `cad`, `power`, `atemp`
- `--level <0-9>`: Compression level (default: `6`)
- `-r`, `--recursive`: Process subdirectories in batch mode
- `--overwrite`: Overwrite existing output files
- `--json`: Output `info`, `stats`, or `version` as JSON

### Examples

```bash
./target/release/gpxm compress route.gpx route_v2.gpxm --v2
./target/release/gpxm compress route.gpx route_v2_min.gpxm --v2 --minimal
./target/release/gpxm compress route.gpx route_v2_sensors.gpxm --v2 --with-sensors
./target/release/gpxm compress route.gpx route_v2_hr.gpxm --v2 --keep-sensors hr,power --no-time
./target/release/gpxm upgrade route_v1.gpxm route_v2.gpxm --with-sensors

./target/release/gpxm compress ./tracks ./archive --v2 --recursive --overwrite
./target/release/gpxm verify ./archive --recursive
./target/release/gpxm export geojson ./archive ./exports --recursive

./target/release/gpxm verify route_v2.gpxm
./target/release/gpxm info route_v2.gpxm --json
./target/release/gpxm stats route_v2.gpxm --json
./target/release/gpxm version --json
./target/release/gpxm export geojson route_v2.gpxm
./target/release/gpxm decode route_v2.gpxm restored.gpx
```

## Error Handling

All operations return `gpxm::Result<T>` with variants of `GpxmError`:

- `GpxmError::InvalidFormat`: invalid header, magic bytes, version, flags, payload length, compression level, size limit violation, checksum mismatch, invalid UTF-8 input, XML parsing error (including non-`<gpx>` root in v2), malformed varint/delta stream, trailing bytes, unknown CLI option/`--remove`/`--keep-sensors` target, or unsupported export format
- `GpxmError::Compression`: failure during raw DEFLATE encoding or decoding
- `GpxmError::Io`: file read or write failure

## License

See the root [`LICENSE`](../LICENSE) file for details.