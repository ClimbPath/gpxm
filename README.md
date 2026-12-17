# GPXM

GPXM is a compact, lossless binary container format for GPX files. It preserves the original GPX byte stream exactly while reducing file size using raw DEFLATE compression and CRC-32 integrity verification.

## Repository Structure

```text
gpxm/
├── specification/
│   └── GPXM-1_0.md
├── gpxm-php/
│   ├── src/
│   ├── bin/
│   │   └── gpxm
│   ├── autoload.php
│   ├── README.md
│   └── LICENSE
├── README.md
├── LICENSE
└── CONTRIBUTING.md
```

## Specification

The full binary format specification is located in [`specification/GPXM-1_0.md`](specification/GPXM-1_0.md).

## Implementations

- **PHP** (`gpxm-php/`): Pure native PHP implementation with zero third-party dependencies, no Composer required, and a built-in CLI tool. See [`gpxm-php/README.md`](gpxm-php/README.md) for usage instructions.

## License

See [`LICENSE`](LICENSE) for details.