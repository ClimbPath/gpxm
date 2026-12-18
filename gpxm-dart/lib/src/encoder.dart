import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'cleaner.dart';
import 'checksum.dart';
import 'delta_codec.dart';
import 'exceptions.dart';
import 'header.dart';
import 'options.dart';

class GpxmEncoder {
  static const int defaultLevel = 6;

  final Cleaner _cleaner;
  final GpxmDeltaCodec _deltaCodec;

  GpxmEncoder({Cleaner? cleaner, GpxmDeltaCodec? deltaCodec})
      : _cleaner = cleaner ?? Cleaner(),
        _deltaCodec = deltaCodec ?? GpxmDeltaCodec();

  Uint8List encode(
    Uint8List gpxBytes, {
    int level = defaultLevel,
    GpxmOptions? options,
  }) {
    _assertValidLevel(level);

    Uint8List payloadInput = gpxBytes;
    if (options != null && options.shouldClean) {
      String xmlText;
      try {
        xmlText = utf8.decode(gpxBytes);
      } on FormatException {
        throw InvalidFormatException('Input GPX is not valid UTF-8.');
      }
      final cleaned = _cleaner.clean(xmlText, options);
      payloadInput = Uint8List.fromList(utf8.encode(cleaned));
    }

    return _compressAndPack(
      payloadInput,
      level,
      GpxmHeader.version1,
      GpxmHeader.defaultFlags,
    );
  }

  Uint8List encodeV2(
    Uint8List gpxBytes, {
    int level = defaultLevel,
    bool includeSensors = false,
  }) {
    _assertValidLevel(level);

    String xmlText;
    try {
      xmlText = utf8.decode(gpxBytes);
    } on FormatException {
      throw InvalidFormatException('Input GPX is not valid UTF-8.');
    }

    final track = _deltaCodec.parseGpx(xmlText);
    final delta = _deltaCodec.encodeTrack(track, includeSensors: includeSensors);

    return _compressAndPack(
      delta.bytes,
      level,
      GpxmHeader.version2,
      delta.flags,
    );
  }

  Uint8List _compressAndPack(
    Uint8List payloadInput,
    int level,
    int version,
    int flags,
  ) {
    final originalSize = payloadInput.length;
    if (originalSize > GpxmHeader.maxUint32) {
      throw InvalidFormatException('Input data exceeds maximum supported size.');
    }

    final Uint8List compressed;
    try {
      final encoder = ZLibEncoder(raw: true, level: level);
      compressed = Uint8List.fromList(encoder.convert(payloadInput));
    } catch (error) {
      throw CompressionException('Failed to deflate payload data: $error');
    }

    final compressedSize = compressed.length;
    if (compressedSize > GpxmHeader.maxUint32) {
      throw InvalidFormatException(
        'Compressed payload exceeds maximum supported size.',
      );
    }

    final checksum = crc32(payloadInput);
    final header = GpxmHeader(
      originalSize: originalSize,
      compressedSize: compressedSize,
      checksum: checksum,
      version: version,
      flags: flags,
    );

    final out = Uint8List(GpxmHeader.size + compressedSize);
    out.setRange(0, GpxmHeader.size, header.toBinary());
    out.setRange(GpxmHeader.size, out.length, compressed);
    return out;
  }

  void _assertValidLevel(int level) {
    if (level < 0 || level > 9) {
      throw InvalidFormatException('Compression level must be between 0 and 9.');
    }
  }

}