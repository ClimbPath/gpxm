# GPXM Version

**Current Version:** `2.0.0`  
**Specifications:** GPXM 1.0 (`specification/GPXM-1_0.md`), GPXM 2.0 (`specification/GPXM-2_0.md`)  
**Release Date:** 2026-12-19  
**Maintainers:** Vosoone & ClimbPath

---

## Changelog

### [2.0.0] – 2026-12-19

Major release introducing the **GPXM 2.0** columnar delta-encoded binary format, full backward compatibility with **GPXM 1.0**, seamless `1.0 → 2.0` upgrading, granular column/sensor filtering, track statistics, batch CLI processing, integrity verification, and direct map/data exports across PHP, JavaScript, Python, Dart, Go, and Rust.

#### Format & Specification
- Added **GPXM 2.0 (`0x02`)** specification in `specification/GPXM-2_0.md` while keeping `specification/GPXM-1_0.md` intact.
- Extended the 18-byte big-endian header `Flags` byte for version `0x02`:
  - `0x01` (`FLAG_DELTA`): Delta-encoded binary payload
  - `0x02` (`FLAG_ELE`): Elevation column (`ele`)
  - `0x04` (`FLAG_TIME`): Timestamp column (`time`)
  - `0x08` (`FLAG_SENSORS`): Sensor columns (`hr`, `cad`, `power`, `atemp`)
  - `0xF0`: Reserved (must be `0`)
- Implemented Structure-of-Arrays (SoA) columnar delta encoding with fixed-point scaling, ZigZag encoding, unsigned LEB128 varints, and LSB-first presence bitmaps for optional columns before raw DEFLATE compression.
- Added strict decoder validation for GPXM 2.0: `FLAG_DELTA` enforcement, UTF-8 validation, `<gpx>` root checks, bounds-checked 64-bit varints and bitmaps, and rejection of trailing bytes.
- Standardized optional column flag-clearing rules for granular v2.0 filtering.

#### New Features Across Implementations
- **Backward Compatibility:** Decoders automatically detect and decode both `0x01` (exact XML restoration) and `0x02` (reconstructed GPX 1.1 XML).
- **Upgrading (`upgrade`):** Convert existing GPXM 1.0 containers directly to GPXM 2.0 with optional column and sensor filtering.
- **Granular v2.0 Filtering:** Added `minimal` (`--minimal`), `no-ele` (`--no-ele`), `no-time` (`--no-time`), `with-sensors` (`--with-sensors`), `keep-sensors` (`--keep-sensors <list>`), and `remove` (`--remove <list>`).
- **Track Statistics (`stats`):** Added header metadata, point count, Haversine distance (`km`), bounding box, elevation (`min`, `max`, `gain`, `loss`), time (`start`, `end`, `durationSeconds`), and per-sensor stats (`min`, `max`, `avg`) with optional `--json` output.
- **Version Reporting (`version` / `--version` / `-V`):** Added package version, implementation name, runtime/platform details, and supported format versions with optional `--json` output.
- **Batch CLI Processing:** Added directory input support with `-r` / `--recursive` and `--overwrite` for `encode`, `compress`, `upgrade`, `decode`, `export`, and `verify`, printing processed/skipped/failed counts and byte-savings summaries.
- **Integrity Verification (`verify`):** Validate header, bounds, payload size, and CRC-32 checksum without writing decoded output.
- **Direct Exports:** Zero-dependency conversion to **GeoJSON** (`LineString`), **Encoded Polyline**, and **CSV**.
- **Structured Inspection:** Added `--json` output to the CLI `info` command.

#### Reference Implementations
- **PHP (`gpxm-php/`):** Added `Varint.php`, `DeltaCodec.php`, and `Exporter.php`; updated `Header`, `Encoder`, `Decoder`, `GPXM`, and CLI (`--v2`, `--version`, `--with-sensors`, `upgrade`, `verify`, `export`, `info --json`).
- **JavaScript (`gpxm-js/`):** Added `varint.js` (using `BigInt`), `delta-codec.js`, and `exporter.js`; updated `header.js`, `encoder.js`, `decoder.js`, `gpxm.js`, and `index.js`. Added self-hosted ES Module import documentation.
- **Python (`gpxm-py/`):** Added `varint.py`, `delta_codec.py`, and `exporter.py`; updated `header.py`, `encoder.py`, `decoder.py`, `gpxm.py`, `__init__.py`, and CLI.
- **Dart (`gpxm-dart/`):** Updated `options.dart`, `delta_codec.dart`, `encoder.dart`, and `gpxm_client.dart` with granular v2.0 filtering, `stats()` / `statsFile()`, and `Gpxm.versionInfo()`; bumped `pubspec.yaml` to `2.0.0`.
- **Go (`gpxm-go/`):** Zero-dependency standard library implementation (`compress/flate`, `hash/crc32`, `encoding/xml`, `encoding/json`) with `Options`, `Stats` / `StatsFile`, `GetVersionInfo`, and standalone CLI supporting batch mode and all v2.0 filtering flags.
- **Rust (`gpxm-rust/`):** Minimal-dependency implementation (`miniz_oxide`) with dedicated namespace-aware `xml.rs` parser/serializer, `options.rs`, `delta.rs`, `encoder.rs`, `decoder.rs`, `exporter.rs`, `lib.rs`, and standalone CLI binary supporting batch mode, `stats`, `version`, and all v2.0 filtering flags.

#### Documentation & Benchmarks
- Updated root `README.md`, `CONTRIBUTING.md`, `specification/GPXM-1_0.md`, `specification/GPXM-2_0.md`, and per-language READMEs.
- Verified real-world compression on a Garmin cycling export with default settings (102 km / 4:45 h):
  - Original `.gpx`: `6.19 MB`
  - GPXM 1.0 (`preserve`): `512 KB` (`-91.7%`)
  - GPXM 2.0 (delta binary): `56.3 KB` (`-99.1%`)

---

### [1.0.0] – 2026-12-17

Initial stable release of the **GPXM 1.0** binary container format and reference implementations across PHP, JavaScript, Python, and Dart.

#### Format & Specification
- Defined the fixed 18-byte big-endian header:
  - Magic (`GPXM`, 4 bytes)
  - Version (`0x01`, 1 byte)
  - Flags (`0x00`, 1 byte)
  - Original Size (`uint32`, 4 bytes)
  - Compressed Size (`uint32`, 4 bytes)
  - CRC-32 Checksum (`uint32`, 4 bytes)
- Standardized raw DEFLATE (RFC 1951) payload compression and IEEE 802.3 CRC-32 integrity verification.
- Documented full specification in `specification/GPXM-1_0.md`, including decoder security requirements and decompression bomb protection (`maxOutputSize`, default 64 MiB).

#### Pre-Compression Cleaning Modes
- Added optional namespace-aware XML cleaning across all four languages without introducing third-party dependencies:
  - `preserve` (default): byte-for-byte lossless container mode; XML is not parsed or modified.
  - `clean`: removes sensor extensions (heart rate, cadence, power, temperature, and additional sensor fields) while retaining coordinates, elevation, timestamps, and track metadata.
  - `custom` / `strip-extensions`: selectively removes specified targets (including Garmin vendor metadata) or strips all GPX `<extensions>` elements.
- Added support for GPX 1.0/1.1, Garmin `TrackPointExtension` v1/v2, `PowerExtension` v1, `GpxExtensions` v3, and Cluetrust `gpxdata`.
- Automatic cleanup of empty wrapper elements (`<gpxtpx:TrackPointExtension>`, `<extensions>`) after filtering.

#### Reference Implementations
- **PHP (`gpxm-php/`):** Pure native PHP 8.1+ library and CLI (`encode`, `compress`, `decode`, `info`) using `gzdeflate()`, `gzinflate()`, `crc32()`, and `DOMDocument`.
- **JavaScript (`gpxm-js/`):** Zero-dependency ES Module using native Web Streams (`CompressionStream` / `DecompressionStream` with `deflate-raw`), `DataView`, `Uint8Array`, `DOMParser`, and `XMLSerializer`.
- **Python (`gpxm-py/`):** Pure native Python 3.10+ library and CLI (`encode`, `compress`, `decode`, `info`) using `zlib`, `struct`, `pathlib`, `sys`, and `xml.dom.minidom`.
- **Dart (`gpxm-dart/`):** Pure native Dart 3.0+ package for Flutter mobile and desktop apps using `dart:io`, `dart:typed_data`, `dart:convert`, and a built-in namespace-aware XML parser/serializer.

#### Documentation & Benchmarks
- Added root `README.md`, `CONTRIBUTING.md`, and per-language READMEs.
- Verified real-world compression on a Garmin running export (5.5 km / 23:45 min):
  - Original `.gpx`: `513 KB`
  - GPXM (`preserve`): `47.7 KB` (`-90.7%`)
  - GPXM (`clean`): `41.7 KB` (`-91.9%`)