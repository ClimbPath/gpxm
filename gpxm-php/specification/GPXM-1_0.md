# GPXM 1.0 Specification

GPXM is a compact, lossless binary container format for GPX files. It preserves the original GPX byte stream exactly.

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
- PHP mapping: `gzdeflate()` for encoding and `gzinflate()` for decoding.
- Default compression level: `6` (valid range: `0`–`9`).

## Integrity Verification

A decoder MUST:

1. Verify the file length is at least 18 bytes.
2. Verify the magic bytes equal `GPXM`.
3. Verify the version byte equals `0x01`.
4. Verify the flags byte equals `0x00`.
5. Verify the remaining payload length equals `Compressed Size`.
6. Decompress the payload using raw DEFLATE.
7. Verify the decompressed byte length equals `Original Size`.
8. Verify the CRC-32 of the decompressed bytes equals `Checksum`.

If any check fails, the decoder MUST reject the input with an error.

## Limits

- Maximum uncompressed GPX size: `4,294,967,295` bytes (`uint32` max, ~4 GiB).
- Maximum compressed payload size: `4,294,967,295` bytes (`uint32` max, ~4 GiB).