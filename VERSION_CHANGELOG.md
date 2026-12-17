# GPXM Version

**Current Version:** `1.0.0`  
**Specification:** GPXM 1.0 (`specification/GPXM-1_0.md`)  
**Release Date:** 2026-12-17  
**Maintainers:** Vosoone & ClimbPath

---

## Changelog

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