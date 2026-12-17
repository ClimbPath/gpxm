# Contributing to GPXM

Thank you for considering contributing to GPXM.

## Project Principles

- Keep implementations simple, fast, reliable, and cross-platform.
- Avoid unnecessary abstractions, frameworks, and third-party runtime dependencies.
- Keep language-specific implementations isolated in their own top-level directories (for example, `gpxm-php/`, `gpxm-js/`, `gpxm-py/`, and `gpxm-dart/`).
- Follow the format defined in [`specification/GPXM-1_0.md`](specification/GPXM-1_0.md) strictly so files encoded in one language always decode cleanly in another.
- Do not add a `.gitignore` file to the repository.
- Avoid committing temporary files, build artifacts, caches, or development outputs.

## Code Style

- Keep source code free of comments and docblocks; use clear names and straightforward functions so the code explains itself.
- Write all code, error messages, CLI output, and documentation in English.
- Keep public APIs small, intuitive, and consistent across languages (`encode`, `decode`, `inspect`, plus file helpers and optional cleaning options where appropriate).
- Prefer native standard-library APIs for compression, hashing, binary packing, XML parsing, and I/O.

## Integrity and Security Requirements

Every implementation must:

1. Verify the input is at least 18 bytes long and starts with the ASCII magic bytes `GPXM`.
2. Reject unsupported version numbers and non-zero flag bytes.
3. Verify the payload length matches `Compressed Size` exactly (rejecting truncated input and trailing garbage bytes).
4. Enforce strict bounds during decompression so malformed payloads cannot exceed `Original Size` or configured memory limits.
5. Verify the decompressed byte length matches `Original Size`.
6. Verify the CRC-32 checksum of the decompressed bytes matches `Checksum`.
7. Restore the encoded byte stream without modification. In default `preserve` mode, input GPX bytes must not be parsed or altered before compression.
8. When cleaning modes are implemented, filter elements by XML namespace and structure (not tag name alone), disable external network access where applicable, and remove empty wrapper elements.

## Adding a New Language Implementation

1. Create a top-level directory named `gpxm-<language>/`.
2. Keep all source code, language-specific documentation, and license files inside that directory.
3. Implement encoding, decoding, and header inspection using native language functionality only (plus optional namespace-aware GPX cleaning matching existing implementations).
4. Add a concise `README.md` inside `gpxm-<language>/` covering requirements, structure, usage, cleaning modes, and error handling.
5. Update the root `README.md` to list the new implementation.

## Submitting Changes

1. Fork the repository and create a branch for your change.
2. Keep pull requests focused and minimal.
3. Verify exact GPX byte-for-byte round-trip restoration, cleaning behavior (if modified), malformed input rejection, and cross-implementation compatibility before opening a pull request.