# GPXM for Dart

Pure native Dart implementation of the GPXM 1.0 binary container format.

- Zero third-party dependencies
- Uses Dart standard libraries only (`dart:io`, `dart:typed_data`, `dart:convert`)
- Bounded streaming decompression to protect against decompression bombs
- Suitable for Flutter mobile and desktop apps (Android, iOS, macOS, Windows, Linux)
- Optional namespace-aware GPX cleaning before compression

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
│       ├── options.dart
│       ├── cleaner.dart
│       └── exceptions.dart
├── pubspec.yaml
└── README.md
```

## Cleaning Modes

By default, GPXM runs in `preserve` mode and compresses the original GPX bytes without parsing XML. When cleaning is enabled, a built-in namespace-aware XML parser inspects namespaces and element structure rather than tag names alone (supporting GPX 1.0/1.1, Garmin `TrackPointExtension` v1/v2, `PowerExtension` v1, `GpxExtensions` v3, and Cluetrust `gpxdata`). Empty wrapper elements (such as `<gpxtpx:TrackPointExtension>` and `<extensions>`) are removed automatically after filtering.

| Data | `preserve` (default) | `clean` | `stripExtensions` |
| :--- | :--- | :--- | :--- |
| GPS coordinates, elevation, timestamps | Keep | Keep | Keep |
| Track name and description | Keep | Keep | Keep |
| Heart rate | Keep | Remove | Remove |
| Cadence | Keep | Remove | Remove |
| Power (Watts) | Keep | Remove | Remove |
| Temperature | Keep | Remove | Remove |
| Other sensor data (`depth`, `speed`, `course`, `bearing`, `distance`, `seaLevelPressure`) | Keep | Remove | Remove |
| Garmin vendor metadata (`GpxExtensions/v3`) | Keep | Keep (customizable) | Remove |
| All other `<extensions>` elements | Keep | Keep | Remove |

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

### Cleaning with `GpxmOptions`

```dart
import 'package:gpxm/gpxm.dart';

final gpxm = Gpxm();

final preserved = gpxm.encodeText(gpxString, options: GpxmOptions.preserve());
final cleaned = gpxm.encodeText(gpxString, options: GpxmOptions.clean());
final stripped = gpxm.encodeText(gpxString, options: GpxmOptions.stripExtensions());

final custom = GpxmOptions(
  clean: true,
  removeHeartRate: true,
  removeCadence: true,
  removePower: true,
  removeTemperature: true,
  removeSensors: false,
  removeVendorMetadata: true,
);

await gpxm.encodeFile(
  '/path/to/track.gpx',
  '/path/to/track_custom.gpxm',
  level: 6,
  options: custom,
);
```

## Error Handling

All errors throw an exception extending `GpxmException`:

- `InvalidFormatException`: invalid header, magic bytes, version, flags, payload length, compression level, size limit violation, checksum mismatch, invalid UTF-8 input, or XML parsing error during cleaning
- `CompressionException`: failure during raw DEFLATE encoding or decoding
- `GpxmIoException`: file read or write failure

## License

See the root [`LICENSE`](../LICENSE) file for details.