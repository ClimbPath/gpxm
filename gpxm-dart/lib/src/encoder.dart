import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'checksum.dart';
import 'cleaner.dart';
import 'delta_codec.dart';
import 'exceptions.dart';
import 'header.dart';
import 'options.dart';

final class GpxmEncoder {
  static const int defaultLevel = 6;

  final Cleaner _cleaner;
  final GpxmDeltaCodec _deltaCodec;

  GpxmEncoder({
    Cleaner cleaner = const Cleaner(),
    GpxmDeltaCodec? deltaCodec,
  })  : _cleaner = cleaner,
        _deltaCodec = deltaCodec ?? _DefaultDeltaCodec();

  Uint8List encode(
    Uint8List gpxData, {
    int level = defaultLevel,
    GpxmOptions? options,
  }) {
    _assertValidLevel(level);
    final opts = options ?? GpxmOptions.preserve();
    Uint8List payload = gpxData;
    if (opts.shouldClean) {
      String xml;
      try {
        xml = utf8.decode(gpxData);
      } on FormatException {
        throw const InvalidFormatException('Input GPX data must be valid UTF-8.');
      }
      final cleaned = _cleaner.clean(xml, opts);
      payload = Uint8List.fromList(utf8.encode(cleaned));
    }
    return _compressAndPack(
      payload,
      level,
      GpxmHeader.version1,
      GpxmHeader.defaultFlags,
    );
  }

  Uint8List encodeText(
    String gpxText, {
    int level = defaultLevel,
    GpxmOptions? options,
  }) {
    return encode(
      Uint8List.fromList(utf8.encode(gpxText)),
      level: level,
      options: options,
    );
  }

  Uint8List encodeV2(
    Uint8List gpxData, {
    int level = defaultLevel,
    bool includeSensors = false,
    GpxmOptions? options,
  }) {
    String xml;
    try {
      xml = utf8.decode(gpxData);
    } on FormatException {
      throw const InvalidFormatException('Input GPX data must be valid UTF-8.');
    }
    return encodeTextV2(
      xml,
      level: level,
      includeSensors: includeSensors,
      options: options,
    );
  }

  Uint8List encodeTextV2(
    String gpxText, {
    int level = defaultLevel,
    bool includeSensors = false,
    GpxmOptions? options,
  }) {
    _assertValidLevel(level);
    final track = _deltaCodec.parseGpx(gpxText);
    final encoded = _deltaCodec.encodeTrack(
      track,
      includeSensors: includeSensors,
      options: options,
    );
    return _compressAndPack(
      encoded.bytes,
      level,
      GpxmHeader.version2,
      encoded.flags,
    );
  }

  Uint8List _compressAndPack(
    Uint8List payload,
    int level,
    int version,
    int flags,
  ) {
    if (payload.length > 0xFFFFFFFF) {
      throw const InvalidFormatException(
        'Input data exceeds maximum supported size.',
      );
    }

    Uint8List compressed;
    try {
      final encoder = ZLibEncoder(level: level, raw: true);
      compressed = Uint8List.fromList(encoder.convert(payload));
    } catch (e) {
      throw CompressionException('Failed to deflate GPXM payload: $e');
    }

    if (compressed.length > 0xFFFFFFFF) {
      throw const InvalidFormatException(
        'Compressed payload exceeds maximum supported size.',
      );
    }

    final header = GpxmHeader(
      version: version,
      flags: flags,
      originalSize: payload.length,
      compressedSize: compressed.length,
      checksum: crc32(payload),
    );

    final headerBytes = header.toBinary();
    final out = Uint8List(headerBytes.length + compressed.length);
    out.setRange(0, headerBytes.length, headerBytes);
    out.setRange(headerBytes.length, out.length, compressed);
    return out;
  }

  void _assertValidLevel(int level) {
    if (level < 0 || level > 9) {
      throw const InvalidFormatException(
        'Compression level must be between 0 and 9.',
      );
    }
  }
}

class _DefaultDeltaCodec extends GpxmDeltaCodec {
  _DefaultDeltaCodec();
}