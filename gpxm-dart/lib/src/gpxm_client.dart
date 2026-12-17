import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'decoder.dart';
import 'encoder.dart';
import 'exceptions.dart';
import 'header.dart';
import 'options.dart';

final class Gpxm {
  final Encoder encoder;
  final Decoder decoder;

  Gpxm({
    Encoder? encoder,
    Decoder? decoder,
    int maxOutputSize = defaultMaxOutputSize,
  })  : encoder = encoder ?? const Encoder(),
        decoder = decoder ?? Decoder(maxOutputSize: maxOutputSize);

  Uint8List encodeBytes(
    Uint8List gpxBytes, {
    int level = defaultCompressionLevel,
    GpxmOptions? options,
  }) {
    return encoder.encodeBytes(gpxBytes, level: level, options: options);
  }

  Uint8List encodeText(
    String gpxText, {
    int level = defaultCompressionLevel,
    GpxmOptions? options,
  }) {
    return encoder.encodeText(gpxText, level: level, options: options);
  }

  Future<Uint8List> decode(Uint8List gpxmData) {
    return decoder.decode(gpxmData);
  }

  Future<String> decodeText(Uint8List gpxmData) async {
    final bytes = await decoder.decode(gpxmData);
    return utf8.decode(bytes);
  }

  Header inspect(Uint8List gpxmData) {
    return decoder.inspect(gpxmData);
  }

  Future<Header> encodeFile(
    String inputPath,
    String outputPath, {
    int level = defaultCompressionLevel,
    GpxmOptions? options,
  }) async {
    final data = await _readFile(inputPath);
    final encoded = encoder.encodeBytes(data, level: level, options: options);
    await _writeFile(outputPath, encoded);
    return Header.fromBinary(encoded);
  }

  Future<Header> decodeFile(String inputPath, String outputPath) async {
    final data = await _readFile(inputPath);
    final header = Header.fromBinary(data);
    final decoded = await decoder.decode(data);
    await _writeFile(outputPath, decoded);
    return header;
  }

  Future<Header> inspectFile(String inputPath) async {
    final file = File(inputPath);
    RandomAccessFile? handle;
    try {
      handle = await file.open();
      final bytes = await handle.read(headerSize);
      return Header.fromBinary(bytes);
    } on GpxmException {
      rethrow;
    } on FileSystemException {
      throw GpxmIoException('Unable to read header from file: $inputPath');
    } finally {
      await handle?.close();
    }
  }

  Future<Uint8List> _readFile(String path) async {
    final file = File(path);
    try {
      return await file.readAsBytes();
    } on FileSystemException {
      throw GpxmIoException('Failed to read file: $path');
    }
  }

  Future<void> _writeFile(String path, Uint8List bytes) async {
    final file = File(path);
    try {
      await file.writeAsBytes(bytes, flush: true);
    } on FileSystemException {
      throw GpxmIoException('Failed to write file: $path');
    }
  }
}