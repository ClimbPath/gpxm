# Contributing to GPXM

Thank you for considering contributing to GPXM.

## Project Principles

- Keep implementations simple, fast, reliable, and cross-platform.
- Avoid unnecessary abstractions, frameworks, and third-party runtime dependencies.
- Keep language-specific implementations isolated in their own top-level directories (`gpxm-php/`, `gpxm-js/`, `gpxm-py/`, `gpxm-dart/`, and `gpxm-rust/`).
- Follow the formats defined in [`specification/GPXM-1_0.md`](specification/GPXM-1_0.md) and [`specification/GPXM-2_0.md`](specification/GPXM-2_0.md) strictly so files encoded in one language decode cleanly in another.
- Preserve backward compatibility: decoders supporting GPXM 2.0 must continue to decode GPXM 1.0 containers automatically.
- Keep real-world integration guides and case studies under `examples/` (see [`examples/CLIMBPATH-EN.md`](examples/CLIMBPATH-EN.md) and [`examples/CLIMBPATH-CS.md`](examples/CLIMBPATH-CS.md)).
- Do not add a `.gitignore` file to the repository.
- Avoid committing temporary files, build artifacts, caches, or development outputs.

## Code Style

- Keep source code free of comments and docblocks; use clear names and straightforward functions so the code explains itself.
- Write all code, error messages, CLI output, and documentation in English.
- Keep public APIs small, intuitive, and consistent across languages (`encode`, `encodeV2`, `decode`, `inspect`, `verify`, `upgrade`, `stats`, `versionInfo`, export helpers `toGeoJson` / `toPolyline` / `toCsv`, plus file helpers and filtering options where appropriate).
- Prefer native standard-library APIs for compression, hashing, binary packing, XML parsing, JSON encoding, and I/O (in Rust, minimal dependency `miniz_oxide` is used for raw DEFLATE).

## Integrity and Security Requirements

Every implementation must:

1. Verify the input is at least 18 bytes long and starts with the ASCII magic bytes `GPXM`.
2. Reject unsupported version numbers (`0x01` and `0x02` only).
3. Validate the `Flags` byte strictly: must be `0x00` for version `0x01`, and must have no reserved bits (`0xF0`) set for version `0x02`.
4. Verify the payload length matches `Compressed Size` exactly (rejecting truncated input and trailing garbage bytes).
5. Enforce strict bounds during decompression so malformed payloads cannot exceed `Original Size` or configured memory limits.
6. Verify the decompressed byte length matches `Original Size`.
7. Verify the CRC-32 checksum of the decompressed bytes matches `Checksum`.
8. For GPXM 1.0, restore the encoded byte stream without modification. In default `preserve` mode, input GPX bytes must not be parsed or altered before compression.
9. For GPXM 2.0, verify `FLAG_DELTA` (`0x01`) is set, reject non-`<gpx>` roots when parsing XML, validate UTF-8 strings, bounds-check all LEB128 varints and optional column presence bitmaps, and reject trailing bytes after the final column.
10. When filtering optional GPXM 2.0 columns (`ele`, `time`, sensors), clear the corresponding flag bit and omit the column whenever it is disabled or contains no values.
11. When cleaning modes are implemented, filter elements by XML namespace and structure (not tag name alone), disable external network access where applicable, and remove empty wrapper elements.

## Adding a New Language Implementation

1. Create a top-level directory named `gpxm-<language>/`.
2. Keep all source code, language-specific documentation, and license files inside that directory.
3. Implement GPXM 1.0 and 2.0 encoding, automatic version-detecting decoding, header inspection, integrity verification (`verify`), v1-to-v2 upgrading (`upgrade`), track statistics (`stats`), version reporting (`version`), granular v2.0 column/sensor filtering (`minimal`, `no-ele`, `no-time`, `with-sensors`, `keep-sensors`, `remove`), and direct exports (GeoJSON, Encoded Polyline, CSV) using native language functionality (plus optional namespace-aware GPX cleaning for v1.0 matching existing implementations).
4. For CLI implementations, support batch directory processing with `-r` / `--recursive` and `--overwrite`, skipping existing output files by default, plus `--json` output for `info`, `stats`, and `version`.
5. Add a concise `README.md` inside `gpxm-<language>/` covering requirements, structure, format versions, filtering/cleaning modes, usage, and error handling.
6. Update the root `README.md` to list the new implementation.

## Submitting Changes

1. Fork the repository and create a branch for your change.
2. Keep pull requests focused and minimal.
3. Verify GPXM 1.0 byte-for-byte round-trip restoration, GPXM 2.0 delta encoding/decoding round-trip (default, `--minimal`, `--with-sensors`, `--keep-sensors`, `--no-ele`, `--no-time`), v1-to-v2 `upgrade`, `stats` and `version` output, batch directory handling, export outputs, cleaning behavior (if modified), malformed input rejection, and cross-implementation compatibility before opening a pull request.