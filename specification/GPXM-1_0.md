# GPXM 1.0 Specification

GPXM is a compact, lossless binary container format for GPX files. It preserves the encoded GPX byte stream exactly.

## Byte Order

All multi-byte integers are unsigned and encoded in **big-endian** byte order.

## File Layout

| Offset | Size (bytes) | Field | Description |
| :--- | :--- | :--- | :--- |
| 0 | 4 | Magic | ASCII bytes `GPXM` (`0x47 0x50 0x58 0x4D`) |
| 4 | 1 | Version | Format version (`0x01` for 1.0) |
| 5 | 1 | Flags | Reserved bitfield (`0x00` in 1.0) |
| 6 | 4 | Original Size | Uncompressed GPX length in bytes (`uint32`) |
| 10 | 4 | Compressed Size | Payload length in bytes (`uint32`) |
| 14 | 4 | Checksum | CRC-32 (IEEE 802.3) of the uncompressed GPX bytes (`uint32`) |
| 18 | *Compressed Size* | Payload | Raw DEFLATE stream (RFC 1951) |

Total header size: **18 bytes**.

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

## Optional Pre-Compression Cleaning

Encoders MAY offer optional namespace-aware XML cleaning prior to encoding:

- `preserve` (default): MUST NOT parse or modify input GPX bytes.
- `clean`: Removes sensor extensions (heart rate, cadence, power, temperature, and other sensor fields) while retaining GPS coordinates, elevation, timestamps, and track metadata.
- `custom` / `strip-extensions`: Selectively removes configured extension targets (`hr`, `cad`, `power`, `atemp`, `sensors`, `vendor`) or all GPX `<extensions>` elements.
- Empty wrapper elements (such as `<gpxtpx:TrackPointExtension>` and `<extensions>`) are removed automatically after filtering.

When cleaning is enabled, `Original Size` and `Checksum` MUST be computed over the cleaned byte stream that is passed to raw DEFLATE. The GPXM 1.0 container header and decoding behavior do not change.

## Recommended Library & CLI Capabilities

Implementations SHOULD provide a consistent core interface across languages:

- **Core operations:** `encode`, `decode`, `inspect`, `verify`, `upgrade` (1.0 → 2.0), and `stats`.
- **Exports:** GeoJSON, Encoded Polyline, and CSV.
- **Version reporting:** Library version, implementation identifier, runtime info, and supported format versions (`1.0`, `2.0`).
- **Batch processing (CLI):** Directory input support with optional recursive traversal (`-r` / `--recursive`), skip-existing by default, and explicit overwrite (`--overwrite`).

## Integrity and Security Verification

A decoder MUST:

1. Verify the input length is at least 18 bytes.
2. Verify the magic bytes equal `GPXM`.
3. Verify the version byte equals `0x01`.
4. Verify the flags byte equals `0x00`.
5. Verify `Original Size` does not exceed the decoder's configured maximum output size limit (recommended default: `67,108,864` bytes / 64 MiB).
6. Verify the remaining payload length equals `Compressed Size` exactly (rejecting truncated input and trailing bytes).
7. Decompress the payload using raw DEFLATE with strict output bounds so malformed payloads cannot expand beyond `Original Size` or the configured memory limit (protection against decompression bombs).
8. Reject streams with trailing or unconsumed data after the DEFLATE end-of-block marker.
9. Verify the decompressed byte length equals `Original Size`.
10. Verify the CRC-32 of the decompressed bytes equals `Checksum`.

If any check fails, the decoder MUST reject the input with an error.

## Limits

- Maximum uncompressed GPX size: `4,294,967,295` bytes (`uint32` max, ~4 GiB).
- Maximum compressed payload size: `4,294,967,295` bytes (`uint32` max, ~4 GiB).