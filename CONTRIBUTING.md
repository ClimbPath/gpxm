# Contributing to GPXM

Thank you for considering contributing to GPXM.

## Project Principles

- Keep implementations simple, fast, reliable, and cross-platform.
- Avoid unnecessary abstractions, frameworks, and third-party runtime dependencies.
- Keep language-specific implementations isolated in their own top-level directories (for example, `gpxm-php/`).
- Follow the format defined in `specification/GPXM-1_0.md`.
- Do not add a `.gitignore` file to the repository.

## Code Style

- Keep source code free of comments and docblocks; use clear names so the code explains itself.
- Write all code, error messages, CLI output, and documentation in English.
- Keep the public API small, intuitive, and consistent.
- Ensure exact byte-for-byte GPX restoration and strict validation of malformed inputs.

## Submitting Changes

1. Fork the repository and create a branch for your change.
2. Keep pull requests focused and minimal.
3. Verify exact GPX round-trip restoration and CLI behavior before opening a pull request.