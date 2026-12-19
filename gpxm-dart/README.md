# GPXM for Dart

Pure native Dart implementation of the GPXM 1.0 and 2.0 binary container formats.

- Zero third-party dependencies
- Uses Dart standard libraries only (`dart:io`, `dart:typed_data`, `dart:convert`, `dart:async`, `dart:math`)
- Bounded streaming decompression to protect against decompression bombs
- Suitable for Flutter mobile and desktop apps (Android, iOS, macOS, Windows, Linux)
- Backward-compatible support for GPXM 1.0 (`preserve` / `clean`) and GPXM 2.0 (columnar delta encoding)
- Granular v2.0 column & sensor filtering via `GpxmOptions` (`minimal()`, `withSensors()`, `includeEle`, `includeTime`, `applyKeepSensors()`, `applyRemoveList()`)
- Track statistics (`stats()`, `statsFile()`) and version reporting (`Gpxm.versionInfo()`)
- Direct export to GeoJSON, Encoded Polyline, and CSV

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
│       ├── varint.dart
│       ├── delta_codec.dart
│       ├── exporter.dart
│       └── exceptions.dart
├── pubspec.yaml
└── README.md
```

## Format Versions

| Feature | GPXM 1.0 (default) | GPXM 2.0 (`encodeV2` / `encodeTextV2`) |
| :--- | :--- | :--- |
| Header | 18 bytes (`version = 0x01`, `flags = 0x00`) | 18 bytes (`version = 0x02`, bitfield `flags`) |
| Payload | Raw XML bytes (compressed with raw DEFLATE) | Columnar (SoA) Delta + ZigZag + Varint (compressed with raw DEFLATE) |
| Byte-for-byte XML restoration | Yes (in `preserve` mode) | No (rebuilds valid GPX 1.1 XML from numeric columns) |
| Optional elevation / time | Filtered via `GpxmOptions` / `Cleaner` | Controlled via `GpxmOptions` (`minimal()`, `includeEle`, `includeTime`) |
| Optional sensor data | Filtered via `GpxmOptions` / `Cleaner` | Controlled via `includeSensors: true` or `GpxmOptions` (`withSensors()`, `applyKeepSensors()`, `applyRemoveList()`) |
| Automatic detection on decode | Yes | Yes |

### GPXM 2.0 Header Flags

- `0x01` (`GpxmHeader.flagDelta`): Delta-encoded binary payload
- `0x02` (`GpxmHeader.flagEle`): Includes elevation column (`ele`)
- `0x04` (`GpxmHeader.flagTime`): Includes timestamp column (`time`)
- `0x08` (`GpxmHeader.flagSensors`): Includes sensor columns (`hr`, `cad`, `power`, `atemp`)

## Cleaning Modes (GPXM 1.0)

By default, GPXM 1.0 runs in `preserve` mode and compresses the original GPX bytes without parsing XML. When cleaning is enabled, a built-in namespace-aware XML parser inspects namespaces and element structure rather than tag names alone (supporting GPX 1.0/1.1, Garmin `TrackPointExtension` v1/v2, `PowerExtension` v1, `GpxExtensions` v3, and Cluetrust `gpxdata`). Empty wrapper elements (such as `<gpxtpx:TrackPointExtension>` and `<extensions>`) are removed automatically after filtering.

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

### Cleaning & Filtering with `GpxmOptions` (GPXM 1.0 & 2.0)

```dart
import 'package:gpxm/gpxm.dart';

final gpxm = Gpxm();

final preserved = gpxm.encodeText(gpxString, options: GpxmOptions.preserve());
final cleaned = gpxm.encodeText(gpxString, options: GpxmOptions.clean());
final stripped = gpxm.encodeText(gpxString, options: GpxmOptions.stripExtensions());

final minimalV2 = gpxm.encodeTextV2(gpxString, options: GpxmOptions.minimal());
final sensorsV2 = gpxm.encodeTextV2(gpxString, options: GpxmOptions.withSensors());

final custom = GpxmOptions()..applyKeepSensors('hr,power')..includeTime = false;
final customV2 = gpxm.encodeTextV2(gpxString, level: 6, options: custom);

final removed = GpxmOptions()..applyRemoveList('atemp,cad,ele');
await gpxm.encodeV2File(
  '/path/to/track.gpx',
  '/path/to/track_custom.gpxm',
  level: 6,
  options: removed,
);
```

### GPXM 2.0, Upgrading, Verification, Stats, Version, and Exports

```dart
import 'package:gpxm/gpxm.dart';

final gpxm = Gpxm();

final v2 = gpxm.encodeTextV2(gpxString, level: 6, includeSensors: false);
final v2Sensors = gpxm.encodeTextV2(gpxString, level: 6, includeSensors: true);

final upgraded = await gpxm.upgrade(
  encoded,
  level: 6,
  options: GpxmOptions.withSensors(),
);
final verifiedHeader = await gpxm.verify(v2);
final restoredXml = await gpxm.decodeText(v2);

final stats = await gpxm.stats(v2);
final version = Gpxm.versionInfo();

final geoJson = await gpxm.toGeoJson(v2);
final polyline = await gpxm.toPolyline(v2);
final csv = await gpxm.toCsv(v2);

await gpxm.encodeV2File('/path/to/track.gpx', '/path/to/track_v2.gpxm');
await gpxm.upgradeFile('/path/to/track_v1.gpxm', '/path/to/track_v2.gpxm');
await gpxm.verifyFile('/path/to/track_v2.gpxm');
final fileStats = await gpxm.statsFile('/path/to/track_v2.gpxm');
await gpxm.exportFile('geojson', '/path/to/track_v2.gpxm', '/path/to/track.geojson');
await gpxm.exportFile('polyline', '/path/to/track_v2.gpxm', '/path/to/track.txt');
await gpxm.exportFile('csv', '/path/to/track_v2.gpxm', '/path/to/track.csv');
```

## Error Handling

All errors throw an exception extending `GpxmException`:

- `InvalidFormatException`: invalid header, magic bytes, version, flags, payload length, compression level, size limit violation, checksum mismatch, invalid UTF-8 input, XML parsing error (including non-`<gpx>` root in v2), malformed varint/delta stream, invalid `applyRemoveList`/`applyKeepSensors` target, or unsupported export format
- `CompressionException`: failure during raw DEFLATE encoding or decoding
- `GpxmIoException`: file read or write failure

## License

See the root [`LICENSE`](../LICENSE) file for details.