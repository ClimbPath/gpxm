import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'checksum.dart';
import 'cleaner.dart';
import 'exceptions.dart';
import 'header.dart';
import 'options.dart';

const int defaultCompressionLevel = 6;

final class Encoder {
  final Cleaner cleaner;

  const Encoder({this.cleaner = const Cleaner()});

  Uint8List encodeBytes(
    Uint8List gpxBytes, {
    int level = defaultCompressionLevel,
    GpxmOptions? options,
  }) {
    if (level < 0 || level > 9) {
      throw const InvalidFormatException(
        'Compression level must be between 0 and 9.',
      );
    }

    final Uint8List payloadInput;
    if (options != null && options.shouldClean) {
      final String xmlText;
      try {
        xmlText = utf8.decode(gpxBytes);
      } on FormatException {
        throw const InvalidFormatException(
          'Input GPX data is not valid UTF-8.',
        );
      }
      final cleaned = cleaner.clean(xmlText, options);
      payloadInput = Uint8List.fromList(utf8.encode(cleaned));
    } else {
      payloadInput = gpxBytes;
    }

    final originalSize = payloadInput.length;
    if (originalSize > maxUint32) {
      throw const InvalidFormatException(
        'Input GPX data exceeds maximum supported size.',
      );
    }

    final Uint8List compressed;
    try {
      final encoder = ZLibEncoder(raw: true, level: level);
      compressed = Uint8List.fromList(encoder.convert(payloadInput));
    } catch (_) {
      throw const CompressionException('Failed to deflate GPX data.');
    }

    final compressedSize = compressed.length;
    if (compressedSize > maxUint32) {
      throw const InvalidFormatException(
        'Compressed payload exceeds maximum supported size.',
      );
    }

    final checksum = crc32(payloadInput);
    final header = Header(
      originalSize: originalSize,
      compressedSize: compressedSize,
      checksum: checksum,
    );

    final result = Uint8List(headerSize + compressedSize);
    result.setRange(0, headerSize, header.toBinary());
    result.setRange(headerSize, headerSize + compressedSize, compressed);

    return result;
  }

  Uint8List encodeText(
    String gpxText, {
    int level = defaultCompressionLevel,
    GpxmOptions? options,
  }) {
    final input = options != null && options.shouldClean
        ? cleaner.clean(gpxText, options)
        : gpxText;
    return encodeBytes(Uint8List.fromList(utf8.encode(input)), level: level);
  }
}