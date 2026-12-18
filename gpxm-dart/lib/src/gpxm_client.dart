import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'decoder.dart';
import 'encoder.dart';
import 'exceptions.dart';
import 'exporter.dart';
import 'header.dart';
import 'options.dart';

class Gpxm {
  final GpxmEncoder _encoder;
  final GpxmDecoder _decoder;
  final GpxmExporter _exporter;

  Gpxm({
    int maxOutputSize = GpxmDecoder.defaultMaxOutputSize,
    GpxmEncoder? encoder,
    GpxmDecoder? decoder,
    GpxmExporter? exporter,
  })  : _encoder = encoder ?? GpxmEncoder(),
        _decoder = decoder ?? GpxmDecoder(maxOutputSize: maxOutputSize),
        _exporter = exporter ?? GpxmExporter();

  Uint8List encode(
    Uint8List gpxBytes, {
    int level = GpxmEncoder.defaultLevel,
    GpxmOptions? options,
  }) {
    return _encoder.encode(gpxBytes, level: level, options: options);
  }

  Uint8List encodeText(
    String gpxText, {
    int level = GpxmEncoder.defaultLevel,
    GpxmOptions? options,
  }) {
    return _encoder.encode(
      Uint8List.fromList(utf8.encode(gpxText)),
      level: level,
      options: options,
    );
  }

  Uint8List encodeV2(
    Uint8List gpxBytes, {
    int level = GpxmEncoder.defaultLevel,
    bool includeSensors = false,
  }) {
    return _encoder.encodeV2(
      gpxBytes,
      level: level,
      includeSensors: includeSensors,
    );
  }

  Uint8List encodeTextV2(
    String gpxText, {
    int level = GpxmEncoder.defaultLevel,
    bool includeSensors = false,
  }) {
    return _encoder.encodeV2(
      Uint8List.fromList(utf8.encode(gpxText)),
      level: level,
      includeSensors: includeSensors,
    );
  }

  Future<Uint8List> decode(Uint8List gpxmData) {
    return _decoder.decode(gpxmData);
  }

  Future<String> decodeText(Uint8List gpxmData) {
    return _decoder.decodeText(gpxmData);
  }

  GpxmHeader inspect(Uint8List gpxmData) {
    return _decoder.inspect(gpxmData);
  }

  Future<GpxmHeader> verify(Uint8List gpxmData) async {
    final result = await _decoder.decodeRaw(gpxmData);
    return result.header;
  }

  Future<Uint8List> upgrade(
    Uint8List gpxmV1Data, {
    int level = GpxmEncoder.defaultLevel,
    bool includeSensors = false,
  }) async {
    final result = await _decoder.decodeRaw(gpxmV1Data);
    if (result.header.version == GpxmHeader.version2) {
      return gpxmV1Data;
    }
    return _encoder.encodeV2(
      result.payload,
      level: level,
      includeSensors: includeSensors,
    );
  }

  Future<String> toGeoJson(Uint8List gpxmData) async {
    final track = await _decoder.decodeTrack(gpxmData);
    return _exporter.toGeoJson(track);
  }

  Future<String> toPolyline(Uint8List gpxmData) async {
    final track = await _decoder.decodeTrack(gpxmData);
    return _exporter.toPolyline(track);
  }

  Future<String> toCsv(Uint8List gpxmData) async {
    final track = await _decoder.decodeTrack(gpxmData);
    return _exporter.toCsv(track);
  }

  Future<GpxmHeader> encodeFile(
    String inputPath,
    String outputPath, {
    int level = GpxmEncoder.defaultLevel,
    GpxmOptions? options,
  }) async {
    final data = await _readFile(inputPath);
    final encoded = encode(data, level: level, options: options);
    await _writeFile(outputPath, encoded);
    return GpxmHeader.fromBinary(encoded);
  }

  Future<GpxmHeader> encodeV2File(
    String inputPath,
    String outputPath, {
    int level = GpxmEncoder.defaultLevel,
    bool includeSensors = false,
  }) async {
    final data = await _readFile(inputPath);
    final encoded = encodeV2(
      data,
      level: level,
      includeSensors: includeSensors,
    );
    await _writeFile(outputPath, encoded);
    return GpxmHeader.fromBinary(encoded);
  }

  Future<GpxmHeader> decodeFile(String inputPath, String outputPath) async {
    final data = await _readFile(inputPath);
    final header = GpxmHeader.fromBinary(data);
    final decoded = await decode(data);
    await _writeFile(outputPath, decoded);
    return header;
  }

  Future<GpxmHeader> upgradeFile(
    String inputPath,
    String outputPath, {
    int level = GpxmEncoder.defaultLevel,
    bool includeSensors = false,
  }) async {
    final data = await _readFile(inputPath);
    final upgraded = await upgrade(
      data,
      level: level,
      includeSensors: includeSensors,
    );
    await _writeFile(outputPath, upgraded);
    return GpxmHeader.fromBinary(upgraded);
  }

  Future<GpxmHeader> verifyFile(String inputPath) async {
    final data = await _readFile(inputPath);
    return verify(data);
  }

  Future<void> exportFile(
    String format,
    String inputPath,
    String outputPath,
  ) async {
    final data = await _readFile(inputPath);
    final String content;
    switch (format.toLowerCase()) {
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
        throw InvalidFormatException('Unsupported export format: $format');
    }
    await _writeFile(outputPath, Uint8List.fromList(utf8.encode(content)));
  }

  Future<GpxmHeader> inspectFile(String inputPath) async {
    try {
      final file = File(inputPath);
      final raf = await file.open();
      try {
        final bytes = await raf.read(GpxmHeader.size);
        return GpxmHeader.fromBinary(bytes);
      } finally {
        await raf.close();
      }
    } on GpxmException {
      rethrow;
    } catch (error) {
      throw GpxmIoException('Unable to read header from file: $error');
    }
  }

  Future<Uint8List> _readFile(String path) async {
    try {
      return await File(path).readAsBytes();
    } catch (error) {
      throw GpxmIoException('Failed to read file: $error');
    }
  }

  Future<void> _writeFile(String path, Uint8List content) async {
    try {
      await File(path).writeAsBytes(content, flush: true);
    } catch (error) {
      throw GpxmIoException('Failed to write file: $error');
    }
  }
}