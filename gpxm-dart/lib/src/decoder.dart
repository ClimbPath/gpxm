import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'checksum.dart';
import 'delta_codec.dart';
import 'exceptions.dart';
import 'header.dart';

class GpxmRawResult {
  final GpxmHeader header;
  final Uint8List payload;

  GpxmRawResult(this.header, this.payload);
}

class GpxmDecoder {
  static const int defaultMaxOutputSize = 67108864;

  final int maxOutputSize;
  final GpxmDeltaCodec _deltaCodec;

  GpxmDecoder({
    this.maxOutputSize = defaultMaxOutputSize,
    GpxmDeltaCodec? deltaCodec,
  }) : _deltaCodec = deltaCodec ?? GpxmDeltaCodec();

  GpxmHeader inspect(Uint8List gpxmData) {
    return GpxmHeader.fromBinary(gpxmData);
  }

  Future<GpxmRawResult> decodeRaw(Uint8List gpxmData) async {
    final header = GpxmHeader.fromBinary(gpxmData);

    if (header.originalSize > maxOutputSize) {
      throw InvalidFormatException(
        'Declared original size exceeds configured maximum output limit.',
      );
    }

    final actualPayloadSize = gpxmData.length - GpxmHeader.size;
    if (actualPayloadSize != header.compressedSize) {
      throw InvalidFormatException(
        'Payload length does not match header compressed size.',
      );
    }

    final payload = Uint8List.sublistView(
      gpxmData,
      GpxmHeader.size,
      GpxmHeader.size + header.compressedSize,
    );

    final decompressed = await _inflateBounded(payload, header.originalSize);

    if (decompressed.length != header.originalSize) {
      throw InvalidFormatException(
        'Decompressed size does not match header original size.',
      );
    }

    if (!verifyCrc32(decompressed, header.checksum)) {
      throw InvalidFormatException('CRC-32 checksum mismatch.');
    }

    return GpxmRawResult(header, decompressed);
  }

  Future<Uint8List> decode(Uint8List gpxmData) async {
    final result = await decodeRaw(gpxmData);
    if (result.header.version == GpxmHeader.version1) {
      return result.payload;
    }

    final track = _deltaCodec.decodeTrack(result.payload, result.header.flags);
    return Uint8List.fromList(utf8.encode(_deltaCodec.buildGpxXml(track)));
  }

  Future<String> decodeText(Uint8List gpxmData) async {
    final bytes = await decode(gpxmData);
    try {
      return utf8.decode(bytes);
    } on FormatException {
      throw InvalidFormatException('Decoded GPX is not valid UTF-8.');
    }
  }

  Future<GpxmTrack> decodeTrack(Uint8List gpxmData) async {
    final result = await decodeRaw(gpxmData);
    if (result.header.version == GpxmHeader.version2) {
      return _deltaCodec.decodeTrack(result.payload, result.header.flags);
    }

    try {
      return _deltaCodec.parseGpx(utf8.decode(result.payload));
    } on FormatException {
      throw InvalidFormatException('Decoded GPX is not valid UTF-8.');
    }
  }

  Future<Uint8List> _inflateBounded(Uint8List payload, int expectedSize) async {
    final decoder = ZLibDecoder(raw: true);
    final builder = BytesBuilder(copy: false);
    var total = 0;

    try {
      final stream = Stream<List<int>>.value(payload).transform(decoder);
      await for (final chunk in stream) {
        total += chunk.length;
        if (total > expectedSize) {
          throw InvalidFormatException(
            'Decompressed size exceeds header original size.',
          );
        }
        builder.add(chunk);
      }
    } on InvalidFormatException {
      rethrow;
    } catch (error) {
      throw CompressionException('Failed to inflate GPXM payload: $error');
    }

    return builder.toBytes();
  }
}