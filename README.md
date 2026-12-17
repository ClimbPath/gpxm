# GPXM

GPXM is a compact, lossless binary container format for GPX files. It preserves the original GPX byte stream exactly while reducing file size using raw DEFLATE compression (RFC 1951) and CRC-32 (IEEE 802.3) integrity verification.

## Format Overview

Every GPXM 1.0 file starts with a fixed 18-byte big-endian header followed by a raw DEFLATE payload:

| Offset | Size (bytes) | Field | Description |
| :--- | :--- | :--- | :--- |
| 0 | 4 | Magic | ASCII `GPXM` (`0x47 0x50 0x58 0x4D`) |
| 4 | 1 | Version | Format version (`0x01`) |
| 5 | 1 | Flags | Reserved bitfield (`0x00`) |
| 6 | 4 | Original Size | Uncompressed GPX byte length (`uint32`) |
| 10 | 4 | Compressed Size | Raw DEFLATE payload length (`uint32`) |
| 14 | 4 | Checksum | CRC-32 of the uncompressed GPX bytes (`uint32`) |
| 18 | *Compressed Size* | Payload | Raw DEFLATE stream |

The full binary format specification is located in [`specification/GPXM-1_0.md`](specification/GPXM-1_0.md).

## Repository Structure

```text
gpxm/
├── specification/   # Format specification (GPXM 1.0)
├── gpxm-php/        # PHP implementation & CLI
├── gpxm-js/         # JavaScript (ES Module) implementation
├── gpxm-py/         # Python implementation & CLI
├── gpxm-dart/       # Dart implementation (Flutter native)
├── README.md
├── LICENSE
└── CONTRIBUTING.md
```

## Implementations

- **PHP** (`gpxm-php/`): Pure native PHP 8.1+ implementation using `gzdeflate()`, `gzinflate()`, and `crc32()`. Zero third-party dependencies, no Composer required, and a built-in CLI tool sharing the same core library. See [`gpxm-php/README.md`](gpxm-php/README.md).
- **JavaScript** (`gpxm-js/`): Zero-dependency ES Module using native Web Streams (`CompressionStream` / `DecompressionStream` with `deflate-raw`), `DataView`, and `Uint8Array`. Works in modern browsers, Node.js, Deno, and Bun, with bounded streaming inflation to guard against decompression bombs. See [`gpxm-js/README.md`](gpxm-js/README.md).
- **Python** (`gpxm-py/`): Pure native Python 3.10+ implementation using `zlib`, `struct`, `pathlib`, and `sys`. Zero third-party dependencies, bounded decompression to guard against decompression bombs, and a built-in CLI tool sharing the same core library. See [`gpxm-py/README.md`](gpxm-py/README.md).
- **Dart** (`gpxm-dart/`): Pure native Dart 3.0+ implementation using `dart:io`, `dart:typed_data`, and `dart:convert`. Zero third-party dependencies, bounded streaming decompression, suitable for Flutter mobile and desktop apps (Android, iOS, macOS, Windows, Linux). See [`gpxm-dart/README.md`](gpxm-dart/README.md).

## Quick Start

### PHP

**CLI:**

```bash
php gpxm-php/bin/gpxm encode input.gpx output.gpxm
php gpxm-php/bin/gpxm info output.gpxm
php gpxm-php/bin/gpxm decode output.gpxm restored.gpx
```

**Library:**

```php
<?php

require __DIR__ . '/gpxm-php/autoload.php';

use GPXM\GPXM;

$gpxm = new GPXM();
$gpxm->encodeFile('input.gpx', 'output.gpxm');
$gpxm->decodeFile('output.gpxm', 'restored.gpx');
```

### JavaScript

```js
import { GPXM } from './gpxm-js/index.js';

const gpxm = new GPXM();
const encoded = await gpxm.encode(gpxString);
const restored = await gpxm.decodeText(encoded);
```

### Python

**CLI:**

```bash
python gpxm-py/bin/gpxm encode input.gpx output.gpxm
python gpxm-py/bin/gpxm info output.gpxm
python gpxm-py/bin/gpxm decode output.gpxm restored.gpx
```

**Library:**

```python
from gpxm import GPXM

gpxm = GPXM()
gpxm.encode_file("input.gpx", "output.gpxm")
gpxm.decode_file("output.gpxm", "restored.gpx")
```

### Dart

```dart
import 'package:gpxm/gpxm.dart';

final gpxm = Gpxm();
final encoded = gpxm.encodeText(gpxString);
final restored = await gpxm.decodeText(encoded);
```

## Design Goals

- Exact byte-for-byte restoration of the original GPX file
- Minimal header overhead (18 bytes)
- Strict validation of magic bytes, version, flags, lengths, and CRC-32 checksum
- Cross-language interoperability with zero external runtime dependencies

## Contributing

Contributions and new language implementations are welcome. See [`CONTRIBUTING.md`](CONTRIBUTING.md) for guidelines.

## License

See [`LICENSE`](LICENSE) for details.