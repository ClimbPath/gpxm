# GPXM 2.0 Specification

GPXM is a compact binary container format for GPX files. It defines two versions sharing the same 18-byte header:

- **GPXM 1.0 (`0x01`):** Lossless raw XML container (preserves the encoded GPX byte stream exactly).
- **GPXM 2.0 (`0x02`):** Columnar (SoA) binary delta-encoded container optimized for high compression ratios and fast numeric reconstruction.

## Byte Order

All multi-byte integers in the 18-byte container header are unsigned and encoded in **big-endian** byte order. Variable-length integers inside the GPXM 2.0 payload use **unsigned LEB128** (little-endian base-128).

## File Layout

| Offset | Size (bytes) | Field | Description |
| :--- | :--- | :--- | :--- |
| 0 | 4 | Magic | ASCII bytes `GPXM` (`0x47 0x50 0x58 0x4D`) |
| 4 | 1 | Version | Format version (`0x01` for 1.0, `0x02` for 2.0) |
| 5 | 1 | Flags | Bitfield (`0x00` in 1.0; see below for 2.0) |
| 6 | 4 | Original Size | Uncompressed payload length in bytes (`uint32`) |
| 10 | 4 | Compressed Size | Compressed payload length in bytes (`uint32`) |
| 14 | 4 | Checksum | CRC-32 (IEEE 802.3) of the uncompressed payload bytes (`uint32`) |
| 18 | *Compressed Size* | Payload | Raw DEFLATE stream (RFC 1951) |

Total header size: **18 bytes**.

### Flags Bitfield

- **Version 1.0 (`0x01`):** MUST be `0x00`.
- **Version 2.0 (`0x02`):**

| Bit | Mask | Constant | Description |
| :--- | :--- | :--- | :--- |
| 0 | `0x01` | `FLAG_DELTA` | MUST be `1` (indicates delta-encoded binary payload) |
| 1 | `0x02` | `FLAG_ELE` | Elevation column (`ele`) is present |
| 2 | `0x04` | `FLAG_TIME` | Timestamp column (`time`) is present |
| 3 | `0x08` | `FLAG_SENSORS` | Sensor columns (`hr`, `cad`, `power`, `atemp`) are present |
| 4–7 | `0xF0` | Reserved | MUST be `0` |

## Compression

- Method: Raw DEFLATE (RFC 1951) without zlib or gzip wrappers.
- Default compression level: `6` (valid range: `0`–`9`).
- Standard-library / minimal-dependency mappings:
  - **PHP:** `gzdeflate()` / `gzinflate()`
  - **JavaScript:** `CompressionStream('deflate-raw')` / `DecompressionStream('deflate-raw')` (uses the runtime engine's default level; no level parameter is exposed by the Web API)
  - **Python:** `zlib.compressobj(level, zlib.DEFLATED, -zlib.MAX_WBITS)` / `zlib.decompressobj(-zlib.MAX_WBITS)`
  - **Dart:** `ZLibEncoder(raw: true, level: level)` / `ZLibDecoder(raw: true)`
  - **Go:** `compress/flate` (`flate.NewWriter()` / `flate.NewReader()`)
  - **Rust:** `miniz_oxide` (`deflate::compress_to_vec()` / `inflate::decompress_to_vec_with_limit()`)

## GPXM 1.0 Payload & Optional Cleaning

In version `0x01`, the uncompressed payload is the GPX XML byte stream. Encoders MAY offer optional namespace-aware XML cleaning prior to encoding:

- `preserve` (default): MUST NOT parse or modify input GPX bytes.
- `clean`: Removes sensor extensions (heart rate, cadence, power, temperature, and other sensor fields) while retaining GPS coordinates, elevation, timestamps, and track metadata.
- `custom` / `strip-extensions`: Selectively removes configured extension targets or all GPX `<extensions>` elements.

When cleaning is enabled, `Original Size` and `Checksum` MUST be computed over the cleaned byte stream that is passed to raw DEFLATE.

## GPXM 2.0 Payload (Columnar Delta Encoding)

In version `0x02`, the uncompressed payload consists of track metadata followed by Structure-of-Arrays (SoA) columns encoded with **Delta + ZigZag + LEB128 Varint**.

### Primitive Encodings

- **Unsigned Varint (`uvarint`):** Little-endian base-128. Each byte stores 7 payload bits; the MSB (`0x80`) is `1` if more bytes follow, `0` on the final byte. Decoders MUST reject streams exceeding 64-bit integer capacity (`shift > 56`).
- **ZigZag (`svarint`):** Maps signed 64-bit integers to unsigned integers so small negative values stay compact:
  - Encode: `(n << 1) ^ (n >> 63)`
  - Decode: `(u >> 1) ^ -(u & 1)`
  - Encoded as `uvarint`.
- **String (`str`):** `uvarint` byte length followed by raw UTF-8 bytes (no null terminator).

### Fixed-Point Scaling

| Field | Scale Factor | Unit / Precision |
| :--- | :--- | :--- |
| `lat`, `lon` | `10,000,000` (`1e7`) | Decimal degrees (~1.1 cm precision) |
| `ele` | `10` (`1e1`) | Meters (0.1 m precision) |
| `time` | `1` | Unix timestamp in UTC seconds |
| `hr` | `1` | Beats per minute (integer) |
| `cad` | `1` | Revolutions / steps per minute (integer) |
| `power` | `1` | Watts (integer) |
| `atemp` | `10` (`1e1`) | Degrees Celsius (0.1 °C precision) |

### Payload Layout

1. `creator` (`str`) — value of the GPX root `creator` attribute (or empty string)
2. `name` (`str`) — track `<name>` (or empty string)
3. `type` (`str`) — track `<type>` (or empty string)
4. `point_count` (`uvarint`) — total number of track/route points (`N`)
5. **Required columns** (always present):
   - `lat` column (`N` delta-encoded `svarint` values, starting from `prev = 0`)
   - `lon` column (`N` delta-encoded `svarint` values, starting from `prev = 0`)
6. **Optional columns** (omitted if corresponding flag bit is `0`):
   - If `FLAG_ELE` (`0x02`): `ele` column
   - If `FLAG_TIME` (`0x04`): `time` column
   - If `FLAG_SENSORS` (`0x08`): `hr`, `cad`, `power`, and `atemp` columns (in that exact order)

### Optional Column Encoding (Presence Bitmap + Delta)

Each optional column consists of:

1. **Presence Bitmap:** `floor((N + 7) / 8)` bytes, LSB-first. Bit `(i & 7)` of byte `(i >> 3)` is `1` if point `i` has a value, or `0` if null/missing.
2. **Values:** One delta-encoded `svarint` (`value - prev`) for each point where the presence bit is `1`, starting from `prev = 0`. Missing points (`0` bits) are skipped and do not update `prev`.

### Column & Sensor Filtering Options

Encoders SHOULD support granular filtering when encoding or upgrading to GPXM 2.0:

- `minimal` (`--minimal`): Omits elevation, timestamps, and all sensor columns (`FLAG_ELE = 0`, `FLAG_TIME = 0`, `FLAG_SENSORS = 0`).
- `no-ele` (`--no-ele`) / `no-time` (`--no-time`): Omits `ele` or `time` independently.
- `with-sensors` (`--with-sensors`): Includes all available sensor columns (`hr`, `cad`, `power`, `atemp`).
- `keep-sensors` (`--keep-sensors <list>`): Keeps only the specified sensor targets (`hr`, `cad`, `power`, `atemp`).
- `remove` (`--remove <list>`): Selectively excludes `hr`, `cad`, `power`, `atemp`, `ele`, or `time`.

Flag clearing rules:
- If an optional column (`ele` or `time`) is excluded or contains no values across all points, its flag bit MUST be `0` and the column omitted from the payload.
- If no enabled sensor column contains any value, `FLAG_SENSORS` (`0x08`) MUST be `0` and all four sensor columns omitted.
- If `FLAG_SENSORS` is `1` while one or more individual sensor columns are disabled or empty, those columns are still written in order with an all-zero presence bitmap and zero delta values.

### Reconstruction

- GPXM 2.0 is **numerically lossless** within the fixed-point scales above, but does **not** preserve original XML formatting, comments, or arbitrary vendor tags outside the supported columns.
- Decoders reconstructing GPX XML output valid GPX 1.1 (`<trk>`, `<trkseg>`, `<trkpt>`) and emit Garmin `gpxtpx:TrackPointExtension` / `pwr:PowerInWatts` blocks when sensor values are present.
- `Original Size` and `Checksum` are computed over the uncompressed binary delta payload.

## Recommended Library & CLI Capabilities

Implementations SHOULD provide consistent operations across languages:

- **Core operations:** `encode`, `encode_v2`, `decode`, `inspect`, `verify`, `upgrade` (1.0 → 2.0), and `stats`.
- **Track statistics (`stats`):** Version, flags, byte sizes, CRC-32, metadata (`creator`, `name`, `type`), point count, Haversine distance (`km`), bounding box, elevation (`min`, `max`, `gain`, `loss`), time (`start`, `end`, `durationSeconds`), and per-sensor summary (`min`, `max`, `avg`). Supports structured JSON output (`--json`).
- **Version reporting (`version` / `--version` / `-V`):** Package name, version, implementation identifier, runtime/target info, and supported format versions (`1.0`, `2.0`). Supports structured JSON output (`--json`).
- **Exports:** GeoJSON, Encoded Polyline, and CSV.
- **Batch processing (CLI):** Directory input support for `encode`, `compress`, `upgrade`, `decode`, `export`, and `verify` with `-r` / `--recursive` and `--overwrite`, skipping existing output files by default and printing a processed/skipped/failed/byte-savings summary.

## Integrity and Security Verification

A decoder MUST:

1. Verify the input length is at least 18 bytes.
2. Verify the magic bytes equal `GPXM`.
3. Verify the version byte equals `0x01` or `0x02`.
4. Verify the flags byte equals `0x00` for version `0x01`, or has no reserved bits (`0xF0`) set for version `0x02`.
5. Verify `Original Size` does not exceed the decoder's configured maximum output size limit (recommended default: `67,108,864` bytes / 64 MiB).
6. Verify the remaining payload length equals `Compressed Size` exactly (rejecting truncated input and trailing bytes).
7. Decompress the payload using raw DEFLATE with strict output bounds so malformed payloads cannot expand beyond `Original Size` or the configured memory limit (protection against decompression bombs).
8. Reject streams with trailing or unconsumed data after the DEFLATE end-of-block marker.
9. Verify the decompressed byte length equals `Original Size`.
10. Verify the CRC-32 of the decompressed bytes equals `Checksum`.
11. For version `0x02`: verify `FLAG_DELTA` (`0x01`) is set, validate UTF-8 strings, bounds-check all varints and column bitmaps, and reject any trailing bytes after the final column.

If any check fails, the decoder MUST reject the input with an error.

## Limits

- Maximum uncompressed payload size: `4,294,967,295` bytes (`uint32` max, ~4 GiB).
- Maximum compressed payload size: `4,294,967,295` bytes (`uint32` max, ~4 GiB).