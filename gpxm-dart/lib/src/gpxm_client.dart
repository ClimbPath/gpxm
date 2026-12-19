import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;
import 'dart:typed_data';

import 'decoder.dart';
import 'encoder.dart';
import 'exceptions.dart';
import 'exporter.dart';
import 'header.dart';
import 'options.dart';

final class Gpxm {
  static const String version = '2.0.0';
  static const int defaultMaxOutputSize = 67108864;

  final GpxmEncoder _encoder;
  final GpxmDecoder _decoder;
  final GpxmExporter _exporter;

  Gpxm({
    int maxOutputSize = defaultMaxOutputSize,
    GpxmEncoder? encoder,
    GpxmDecoder? decoder,
    GpxmExporter? exporter,
  })  : _encoder = encoder ?? GpxmEncoder(),
        _decoder = decoder ?? GpxmDecoder(maxOutputSize: maxOutputSize),
        _exporter = exporter ?? GpxmExporter();

  Uint8List encode(
    Uint8List gpxData, {
    int level = GpxmEncoder.defaultLevel,
    GpxmOptions? options,
  }) {
    return _encoder.encode(gpxData, level: level, options: options);
  }

  Uint8List encodeText(
    String gpxText, {
    int level = GpxmEncoder.defaultLevel,
    GpxmOptions? options,
  }) {
    return _encoder.encodeText(gpxText, level: level, options: options);
  }

  Uint8List encodeV2(
    Uint8List gpxData, {
    int level = GpxmEncoder.defaultLevel,
    bool includeSensors = false,
    GpxmOptions? options,
  }) {
    return _encoder.encodeV2(
      gpxData,
      level: level,
      includeSensors: includeSensors,
      options: options,
    );
  }

  Uint8List encodeTextV2(
    String gpxText, {
    int level = GpxmEncoder.defaultLevel,
    bool includeSensors = false,
    GpxmOptions? options,
  }) {
    return _encoder.encodeTextV2(
      gpxText,
      level: level,
      includeSensors: includeSensors,
      options: options,
    );
  }

  GpxmHeader inspect(Uint8List gpxmData) {
    return _decoder.inspect(gpxmData);
  }

  Future<Uint8List> decode(Uint8List gpxmData) {
    return _decoder.decode(gpxmData);
  }

  Future<String> decodeText(Uint8List gpxmData) async {
    final bytes = await decode(gpxmData);
    return utf8.decode(bytes);
  }

  Future<GpxmHeader> verify(Uint8List gpxmData) async {
    final raw = await _decoder.decodeRaw(gpxmData);
    return raw.header;
  }

  Future<Uint8List> upgrade(
    Uint8List gpxmData, {
    int level = GpxmEncoder.defaultLevel,
    bool includeSensors = false,
    GpxmOptions? options,
  }) async {
    final raw = await _decoder.decodeRaw(gpxmData);

    if (raw.header.version == GpxmHeader.version2) {
      return gpxmData;
    }

    return _encoder.encodeV2(
      raw.payload,
      level: level,
      includeSensors: includeSensors,
      options: options,
    );
  }

  Future<Map<String, dynamic>> stats(Uint8List gpxmData) async {
    final raw = await _decoder.decodeRaw(gpxmData);
    final header = raw.header;
    final track = await _decoder.decodeTrack(gpxmData);
    final points = track.points;
    final count = points.length;

    var distanceMeters = 0.0;
    double? minLat;
    double? maxLat;
    double? minLon;
    double? maxLon;
    double? minEle;
    double? maxEle;
    var eleGain = 0.0;
    var eleLoss = 0.0;
    double? prevEle;
    int? startTime;
    int? endTime;

    final hrValues = <num>[];
    final cadValues = <num>[];
    final powerValues = <num>[];
    final atempValues = <num>[];

    for (var i = 0; i < count; i++) {
      final pt = points[i];

      minLat = minLat == null ? pt.lat : math.min(minLat, pt.lat);
      maxLat = maxLat == null ? pt.lat : math.max(maxLat, pt.lat);
      minLon = minLon == null ? pt.lon : math.min(minLon, pt.lon);
      maxLon = maxLon == null ? pt.lon : math.max(maxLon, pt.lon);

      if (i > 0) {
        final prev = points[i - 1];
        distanceMeters += _haversine(
          prev.lat,
          prev.lon,
          pt.lat,
          pt.lon,
        );
      }

      if (pt.ele != null) {
        final ele = pt.ele!;

        minEle = minEle == null ? ele : math.min(minEle, ele);
        maxEle = maxEle == null ? ele : math.max(maxEle, ele);

        if (prevEle != null) {
          final diff = ele - prevEle;

          if (diff > 0) {
            eleGain += diff;
          } else if (diff < 0) {
            eleLoss += diff.abs();
          }
        }

        prevEle = ele;
      }

      if (pt.time != null) {
        final ts = pt.time!;
        startTime = startTime == null ? ts : math.min(startTime, ts);
        endTime = endTime == null ? ts : math.max(endTime, ts);
      }

      if (pt.hr != null) hrValues.add(pt.hr!);
      if (pt.cad != null) cadValues.add(pt.cad!);
      if (pt.power != null) powerValues.add(pt.power!);
      if (pt.atemp != null) atempValues.add(pt.atemp!);
    }

    final sensors = <String, Map<String, num>>{};

    void addSensor(String key, List<num> vals) {
      if (vals.isEmpty) return;

      num minV = vals.first;
      num maxV = vals.first;
      double sum = 0;

      for (final v in vals) {
        if (v < minV) minV = v;
        if (v > maxV) maxV = v;
        sum += v.toDouble();
      }

      sensors[key] = {
        'min': minV,
        'max': maxV,
        'avg': ((sum / vals.length) * 10).round() / 10,
      };
    }

    addSensor('hr', hrValues);
    addSensor('cad', cadValues);
    addSensor('power', powerValues);
    addSensor('atemp', atempValues);

    final durationSeconds = (startTime != null && endTime != null)
        ? math.max(0, endTime - startTime)
        : null;

    return {
      'version': header.version,
      'flags': '0x${header.flags.toRadixString(16).toUpperCase().padLeft(2, '0')}',
      'originalSize': header.originalSize,
      'compressedSize': header.compressedSize,
      'totalSize': header.compressedSize + GpxmHeader.size,
      'crc32': header.checksum.toRadixString(16).toUpperCase().padLeft(8, '0'),
      'creator': track.creator,
      'name': track.name,
      'type': track.type,
      'points': count,
      'distanceKm': ((distanceMeters / 1000.0) * 1000).round() / 1000,
      'bounds': count > 0
          ? {
              'minLat': minLat,
              'maxLat': maxLat,
              'minLon': minLon,
              'maxLon': maxLon,
            }
          : null,
      'elevation': (minEle != null && maxEle != null)
          ? {
              'min': (minEle * 100).round() / 100,
              'max': (maxEle * 100).round() / 100,
              'gain': (eleGain * 100).round() / 100,
              'loss': (eleLoss * 100).round() / 100,
            }
          : null,
      'time': (startTime != null && endTime != null)
          ? {
              'start': _formatIso(startTime),
              'end': _formatIso(endTime),
              'durationSeconds': durationSeconds,
            }
          : null,
      'sensors': sensors,
    };
  }

  Future<String> toGeoJson(Uint8List gpxmData) async {
    return _exporter.toGeoJson(
      await _decoder.decodeTrack(gpxmData),
    );
  }

  Future<String> toPolyline(Uint8List gpxmData) async {
    return _exporter.toPolyline(
      await _decoder.decodeTrack(gpxmData),
    );
  }

  Future<String> toCsv(Uint8List gpxmData) async {
    return _exporter.toCsv(
      await _decoder.decodeTrack(gpxmData),
    );
  }

  Future<GpxmHeader> encodeFile(
    String inputPath,
    String outputPath, {
    int level = GpxmEncoder.defaultLevel,
    GpxmOptions? options,
  }) async {
    final data = await _readBytes(inputPath);
    final encoded = encode(data, level: level, options: options);

    await _writeBytes(outputPath, encoded);

    return GpxmHeader.fromBinary(encoded);
  }

  Future<GpxmHeader> encodeV2File(
    String inputPath,
    String outputPath, {
    int level = GpxmEncoder.defaultLevel,
    bool includeSensors = false,
    GpxmOptions? options,
  }) async {
    final data = await _readBytes(inputPath);

    final encoded = encodeV2(
      data,
      level: level,
      includeSensors: includeSensors,
      options: options,
    );

    await _writeBytes(outputPath, encoded);

    return GpxmHeader.fromBinary(encoded);
  }

  Future<GpxmHeader> decodeFile(
    String inputPath,
    String outputPath,
  ) async {
    final data = await _readBytes(inputPath);
    final header = GpxmHeader.fromBinary(data);
    final decoded = await decode(data);

    await _writeBytes(outputPath, decoded);

    return header;
  }

  Future<GpxmHeader> inspectFile(String inputPath) async {
    return inspect(await _readBytes(inputPath));
  }

  Future<GpxmHeader> verifyFile(String inputPath) async {
    return verify(await _readBytes(inputPath));
  }

  Future<Map<String, dynamic>> statsFile(String inputPath) async {
    return stats(await _readBytes(inputPath));
  }

  Future<GpxmHeader> upgradeFile(
    String inputPath,
    String outputPath, {
    int level = GpxmEncoder.defaultLevel,
    bool includeSensors = false,
    GpxmOptions? options,
  }) async {
    final data = await _readBytes(inputPath);

    final upgraded = await upgrade(
      data,
      level: level,
      includeSensors: includeSensors,
      options: options,
    );

    await _writeBytes(outputPath, upgraded);

    return GpxmHeader.fromBinary(upgraded);
  }

  Future<void> exportFile(
    String format,
    String inputPath,
    String outputPath,
  ) async {
    final data = await _readBytes(inputPath);
    final target = format.toLowerCase();

    String content;

    switch (target) {
      case 'geojson':
        content = await toGeoJson(data);
        break;

      case 'polyline':
        content = await toPolyline(data);
        break;

      case 'csv':
        content = await toCsv(data);
        break;

      default:
        throw InvalidFormatException(
          'Unsupported export format: $format',
        );
    }

    await _writeBytes(
      outputPath,
      Uint8List.fromList(utf8.encode(content)),
    );
  }

  static Map<String, dynamic> versionInfo() {
    return {
      'name': 'gpxm',
      'version': version,
      'implementation': 'gpxm-dart',
      'runtime': 'Dart ${Platform.version.split(' ').first}',
      'formats': ['1.0', '2.0'],
    };
  }

  Future<Uint8List> _readBytes(String path) async {
    try {
      return await File(path).readAsBytes();
    } on FileSystemException catch (e) {
      throw GpxmIoException(
        'Failed to read file $path: ${e.message}',
      );
    }
  }

  Future<void> _writeBytes(
    String path,
    Uint8List data,
  ) async {
    try {
      final file = File(path);

      await file.parent.create(recursive: true);
      await file.writeAsBytes(data, flush: true);
    } on FileSystemException catch (e) {
      throw GpxmIoException(
        'Failed to write file $path: ${e.message}',
      );
    }
  }

  String _formatIso(int timestamp) {
    final dt = DateTime.fromMillisecondsSinceEpoch(
      timestamp * 1000,
      isUtc: true,
    );

    final y = dt.year.toString().padLeft(4, '0');
    final m = dt.month.toString().padLeft(2, '0');
    final d = dt.day.toString().padLeft(2, '0');
    final h = dt.hour.toString().padLeft(2, '0');
    final min = dt.minute.toString().padLeft(2, '0');
    final s = dt.second.toString().padLeft(2, '0');

    return '$y-$m-${d}T$h:$min:${s}Z';
  }

  double _haversine(
    double lat1,
    double lon1,
    double lat2,
    double lon2,
  ) {
    const r = 6371000.0;

    final p1 = lat1 * math.pi / 180.0;
    final p2 = lat2 * math.pi / 180.0;
    final dp = (lat2 - lat1) * math.pi / 180.0;
    final dl = (lon2 - lon1) * math.pi / 180.0;

    final a = math.sin(dp / 2) * math.sin(dp / 2) +
        math.cos(p1) *
            math.cos(p2) *
            math.sin(dl / 2) *
            math.sin(dl / 2);

    return 2 * r * math.asin(math.min(1.0, math.sqrt(a)));
  }
}
