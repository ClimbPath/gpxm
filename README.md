# GPXM

GPXM is a compact binary container format for GPX files. It uses raw DEFLATE compression (RFC 1951) and CRC-32 (IEEE 802.3) integrity verification across two backward-compatible versions:

- **GPXM 1.0 (`0x01`):** Lossless raw XML container (preserves the original GPX byte stream exactly).
- **GPXM 2.0 (`0x02`):** Columnar (SoA) binary delta-encoded container optimized for maximum compression and fast reconstruction.

## Format Overview

Every GPXM file starts with a fixed 18-byte big-endian header followed by a raw DEFLATE payload:

| Offset | Size (bytes) | Field | Description |
| :--- | :--- | :--- | :--- |
| 0 | 4 | Magic | ASCII `GPXM` (`0x47 0x50 0x58 0x4D`) |
| 4 | 1 | Version | Format version (`0x01` for 1.0, `0x02` for 2.0) |
| 5 | 1 | Flags | `0x00` in 1.0; bitfield in 2.0 (`0x01` delta, `0x02` ele, `0x04` time, `0x08` sensors) |
| 6 | 4 | Original Size | Uncompressed payload length in bytes (`uint32`) |
| 10 | 4 | Compressed Size | Raw DEFLATE payload length in bytes (`uint32`) |
| 14 | 4 | Checksum | CRC-32 of the uncompressed payload bytes (`uint32`) |
| 18 | *Compressed Size* | Payload | Raw DEFLATE stream |

The full binary format specifications are located in [`specification/GPXM-1_0.md`](specification/GPXM-1_0.md) and [`specification/GPXM-2_0.md`](specification/GPXM-2_0.md).

## Compression Example

Real-world sample exported from Garmin with default settings (**cycling, 102 km / 4:45 h**):

| Stage | File Size | Size Reduction | Share of Original |
| :--- | :--- | :--- | :--- |
| Original `.gpx` (exported from Garmin) | 6.19 MB | — | 100.0% |
| GPXM 1.0 (default `preserve` mode) | 512 KB | -91.7% | 8.3% |
| GPXM 2.0 (default delta binary mode) | 56.3 KB | -99.1% | 0.9% |

## Cleaning & Filtering Modes

### GPXM 1.0 Cleaning

PHP, JavaScript, Python, Dart, and Go implementations support optional namespace-aware GPX cleaning before compression in GPXM 1.0 (Rust currently operates in `preserve` mode for v1.0). Filtering inspects XML namespaces and element structure rather than tag names alone (supporting GPX 1.0/1.1, Garmin `TrackPointExtension` v1/v2, `PowerExtension` v1, `GpxExtensions` v3, and Cluetrust `gpxdata`), and removes empty wrapper elements automatically where applicable.

- **`preserve` (default):** Keeps all original GPX bytes untouched without parsing XML.
- **`clean`:** Removes sensor extensions (heart rate, cadence, power, temperature, and other sensor fields) while keeping GPS coordinates, elevation, timestamps, and track metadata.
- **`custom` / `strip-extensions`:** Selectively remove specific targets (including Garmin vendor metadata) or strip all `<extensions>` elements.

### GPXM 2.0 Column & Sensor Filtering

In **GPXM 2.0**, sensor columns (`hr`, `cad`, `power`, `atemp`) are excluded by default. Granular filtering options are available in Dart, Go, and Rust:

- **`--minimal`:** Drops elevation (`ele`), timestamps (`time`), and all sensor columns for maximum compression.
- **`--no-ele` / `--no-time`:** Omit elevation or timestamp columns independently.
- **`--with-sensors`:** Include all available sensor columns (`hr`, `cad`, `power`, `atemp`).
- **`--keep-sensors <list>`:** Keep only the specified sensors (e.g., `hr,power`).
- **`--remove <list>`:** Exclude specific targets (`hr`, `cad`, `power`, `atemp`, `sensors`, `vendor`, `ele`, `time`).

## Repository Structure

```text
gpxm/
├── specification/   # Format specifications (GPXM-1_0.md, GPXM-2_0.md)
├── gpxm-php/        # PHP implementation & CLI
├── gpxm-js/         # JavaScript (ES Module) implementation
├── gpxm-py/         # Python implementation & CLI
├── gpxm-dart/       # Dart implementation (Flutter native)
├── gpxm-go/         # Go implementation & CLI
├── gpxm-rust/       # Rust implementation & CLI (Windows .exe target)
├── VERSION.md       # Current version and changelog
├── README.md
├── LICENSE
└── CONTRIBUTING.md
```

## Implementations

All six implementations support **GPXM 1.0 and 2.0**, automatic version detection on decode, v1-to-v2 upgrading (`upgrade`), integrity verification (`verify`), and direct exports (**GeoJSON**, **Encoded Polyline**, **CSV**):

- **PHP** (`gpxm-php/`): Pure native PHP 8.1+ implementation using `gzdeflate()`, `gzinflate()`, `crc32()`, and `DOMDocument`. Zero third-party dependencies, no Composer required, and a built-in CLI tool sharing the same core library. See [`gpxm-php/README.md`](gpxm-php/README.md).
- **JavaScript** (`gpxm-js/`): Zero-dependency ES Module using native Web APIs (`CompressionStream` / `DecompressionStream` with `deflate-raw`, `DataView`, `Uint8Array`, `BigInt`, `DOMParser`, `XMLSerializer`). Works in modern browsers, Node.js, Deno, and Bun, with bounded streaming inflation. See [`gpxm-js/README.md`](gpxm-js/README.md).
- **Python** (`gpxm-py/`): Pure native Python 3.10+ implementation using `zlib`, `struct`, `json`, `datetime`, `pathlib`, `sys`, and `xml.dom.minidom`. Zero third-party dependencies, bounded decompression, and a built-in CLI tool sharing the same core library. See [`gpxm-py/README.md`](gpxm-py/README.md).
- **Dart** (`gpxm-dart/`): Pure native Dart 3.0+ implementation using `dart:io`, `dart:typed_data`, `dart:convert`, `dart:async`, `dart:math`, and built-in XML parsing/cleaning. Zero third-party dependencies, bounded streaming decompression, granular v2.0 `GpxmOptions`, `stats()`, `versionInfo()`, suitable for Flutter mobile and desktop apps (Android, iOS, macOS, Windows, Linux). See [`gpxm-dart/README.md`](gpxm-dart/README.md).
- **Go** (`gpxm-go/`): Pure native Go 1.22+ implementation using `compress/flate`, `hash/crc32`, `encoding/binary`, `encoding/xml`, and `encoding/json`. Zero third-party dependencies, compiles to a single standalone CLI binary with batch mode, `stats`, `version`, and v2.0 filtering. See [`gpxm-go/README.md`](gpxm-go/README.md).
- **Rust** (`gpxm-rust/`): Fast native Rust (Edition 2021) library and CLI using `miniz_oxide` for raw DEFLATE and pure Rust for CRC-32, varint, namespace-aware XML parsing (`xml.rs`), exporters, `stats`, `version`, batch mode, and v2.0 filtering. See [`gpxm-rust/README.md`](gpxm-rust/README.md).

## Windows Executable (`gpxm.exe`)

The Rust implementation compiles into a standalone Windows executable with no runtime dependencies required.

### Building `gpxm.exe`

```powershell
cd gpxm-rust
cargo build --release
```

The binary is created at `gpxm-rust\target\release\gpxm.exe`. You can copy it to a directory on your `PATH` (for example, `C:\Users\<you>\bin\gpxm.exe`) to run `gpxm` from any folder.

### Common Commands (PowerShell)

```powershell
gpxm version --json
gpxm encode "track.gpx" "track.gpxm" --v2 --with-sensors --overwrite
gpxm encode "track.gpx" "track_min.gpxm" --v2 --minimal --overwrite
gpxm encode "track.gpx" "track_hr.gpxm" --v2 --keep-sensors hr,power --no-time --overwrite
gpxm upgrade "old_v1.gpxm" "new_v2.gpxm" --with-sensors
gpxm verify "track.gpxm"
gpxm info "track.gpxm" --json
gpxm stats "track.gpxm" --json
gpxm export geojson "track.gpxm" "track.geojson"
gpxm export polyline "track.gpxm" "track.txt"
gpxm export csv "track.gpxm" "track.csv"
gpxm decode "track.gpxm" "restored.gpx" --overwrite
```

### Batch Processing

Pass a directory instead of a single file to process multiple files at once. Existing outputs are skipped unless `--overwrite` is supplied.

```powershell
gpxm encode ".\tracks" ".\archive" --v2 --recursive --overwrite
gpxm verify ".\archive" --recursive
gpxm export geojson ".\archive" ".\exports" --recursive
```

> **Windows Smart App Control note:** Freshly compiled, unsigned `.exe` binaries may be blocked on Windows 11 with **os error 4551** (`Policy ID {0283ac0f-fff1-49ae-ada1-8a933130cad6}` / Smart App Control). In that case, you can either sign the binary with a trusted code-signing certificate, run the Rust build inside WSL2, or use the interpreted Python/PHP CLIs (`python gpxm-py/bin/gpxm ...` or `php gpxm-php/bin/gpxm ...`).

## Quick Start

### PHP

**CLI:**

```bash
php gpxm-php/bin/gpxm compress input.gpx output.gpxm --v2
php gpxm-php/bin/gpxm upgrade old_v1.gpxm new_v2.gpxm
php gpxm-php/bin/gpxm verify output.gpxm
php gpxm-php/bin/gpxm info output.gpxm --json
php gpxm-php/bin/gpxm export geojson output.gpxm
php gpxm-php/bin/gpxm decode output.gpxm restored.gpx
```

**Library:**

```php
<?php

require __DIR__ . '/gpxm-php/autoload.php';

use GPXM\GPXM;

$gpxm = new GPXM();
$gpxm->encodeV2File('input.gpx', 'output.gpxm');
$gpxm->verifyFile('output.gpxm');
$gpxm->exportFile('geojson', 'output.gpxm', 'output.geojson');
$gpxm->decodeFile('output.gpxm', 'restored.gpx');
```

### JavaScript

```js
import { GPXM } from './gpxm-js/index.js';

const gpxm = new GPXM();
const encoded = await gpxm.encodeV2(gpxString, false);
await gpxm.verify(encoded);
const geojson = await gpxm.toGeoJson(encoded);
const restored = await gpxm.decodeText(encoded);
```

### Python

**CLI:**

```bash
python gpxm-py/bin/gpxm compress input.gpx output.gpxm --v2
python gpxm-py/bin/gpxm upgrade old_v1.gpxm new_v2.gpxm
python gpxm-py/bin/gpxm verify output.gpxm
python gpxm-py/bin/gpxm info output.gpxm --json
python gpxm-py/bin/gpxm export geojson output.gpxm
python gpxm-py/bin/gpxm decode output.gpxm restored.gpx
```

**Library:**

```python
from gpxm import GPXM

gpxm = GPXM()
gpxm.encode_v2_file("input.gpx", "output.gpxm")
gpxm.verify_file("output.gpxm")
gpxm.export_file("geojson", "output.gpxm", "output.geojson")
gpxm.decode_file("output.gpxm", "restored.gpx")
```

### Dart

```dart
import 'package:gpxm/gpxm.dart';

final gpxm = Gpxm();
final encoded = gpxm.encodeTextV2(gpxString, options: GpxmOptions.withSensors());
await gpxm.verify(encoded);
final stats = await gpxm.stats(encoded);
final version = Gpxm.versionInfo();
final geoJson = await gpxm.toGeoJson(encoded);
final restored = await gpxm.decodeText(encoded);
```

### Go

```bash
go build -o gpxm ./gpxm-go/cmd/gpxm
./gpxm compress input.gpx output.gpxm --v2
./gpxm upgrade old_v1.gpxm new_v2.gpxm
./gpxm verify output.gpxm
./gpxm info output.gpxm --json
./gpxm stats output.gpxm --json
./gpxm version --json
./gpxm export geojson output.gpxm
./gpxm decode output.gpxm restored.gpx
```

### Rust

```bash
cargo build --release --manifest-path gpxm-rust/Cargo.toml
./gpxm-rust/target/release/gpxm compress input.gpx output.gpxm --v2
./gpxm-rust/target/release/gpxm upgrade old_v1.gpxm new_v2.gpxm
./gpxm-rust/target/release/gpxm verify output.gpxm
./gpxm-rust/target/release/gpxm info output.gpxm --json
./gpxm-rust/target/release/gpxm stats output.gpxm --json
./gpxm-rust/target/release/gpxm version --json
./gpxm-rust/target/release/gpxm export geojson output.gpxm
./gpxm-rust/target/release/gpxm decode output.gpxm restored.gpx
```

## Design Goals

- Exact byte-for-byte restoration of the original GPX file in GPXM 1.0 `preserve` mode
- Maximum compression with columnar delta encoding (Delta + ZigZag + Varint + SoA) in GPXM 2.0
- Automatic backward compatibility and seamless upgrading from GPXM 1.0 to 2.0
- Granular column and sensor filtering across modern GPS metrics
- Direct export to GeoJSON, Encoded Polyline, and CSV without external libraries
- Track statistics, batch CLI processing, and structured JSON output
- Minimal header overhead (18 bytes) and strict CRC-32 / bounds validation
- Cross-language interoperability with minimal or zero external runtime dependencies

## Contributing

Contributions and new language implementations are welcome. See [`CONTRIBUTING.md`](CONTRIBUTING.md) for guidelines.

## License

See [`LICENSE`](LICENSE) for details.