# GPXM for Dart

Pure native Dart implementation of the GPXM 1.0 binary container format.

- Zero third-party dependencies
- Uses Dart standard libraries only (`dart:io`, `dart:typed_data`, `dart:convert`)
- Bounded streaming decompression to protect against decompression bombs
- Suitable for Flutter mobile and desktop apps (Android, iOS, macOS, Windows, Linux)

## Requirements

- Dart SDK `>=3.0.0 <4.0.0`

## Platform Note

This package relies on `dart:io` (`ZLibEncoder` / `ZLibDecoder` with `raw: true`). It runs on native platforms (Android, iOS, macOS, Windows, Linux). For Flutter Web, use [`gpxm-js/`](../gpxm-js/) via JS interop.

## Structure

```text
gpxm-dart/
├── lib/
│   ├── gpxm.dart
│   └── src/
│       ├── gpxm_client.dart
│       ├── encoder.dart
│       ├── decoder.dart
│       ├── header.dart
│       ├── checksum.dart
│       └── exceptions.dart
├── pubspec.yaml
└── README.md
```

## Installation

Add `gpxm` as a local path dependency in your project's `pubspec.yaml`:

```yaml
dependencies:
  gpxm:
    path: path/to/gpxm-dart
```

## Usage

```dart
import 'package:gpxm/gpxm.dart';

final gpxm = Gpxm(maxOutputSize: 64 * 1024 * 1024);

final encoded = gpxm.encodeText(gpxString, level: 6);
final header = gpxm.inspect(encoded);
final decodedBytes = await gpxm.decode(encoded);
final decodedText = await gpxm.decodeText(encoded);

await gpxm.encodeFile('/path/to/track.gpx', '/path/to/track.gpxm', level: 6);
final fileHeader = await gpxm.inspectFile('/path/to/track.gpxm');
await gpxm.decodeFile('/path/to/track.gpxm', '/path/to/restored.gpx');
```

- `level` defaults to `6` (valid range: `0`–`9`).
- `maxOutputSize` defaults to `67108864` bytes (64 MiB).

## Error Handling

All errors throw an exception extending `GpxmException`:

- `InvalidFormatException`: invalid header, magic bytes, version, flags, payload length, compression level, size limit violation, or checksum mismatch
- `CompressionException`: failure during raw DEFLATE encoding or decoding
- `GpxmIoException`: file read or write failure

## License

See the root [`LICENSE`](../LICENSE) file for details.