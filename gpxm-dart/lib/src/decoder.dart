import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'checksum.dart';
import 'exceptions.dart';
import 'header.dart';

const int defaultMaxOutputSize = 64 * 1024 * 1024;

final class Decoder {
  final int maxOutputSize;

  Decoder({this.maxOutputSize = defaultMaxOutputSize}) {
    if (maxOutputSize < 0) {
      throw const InvalidFormatException('maxOutputSize must be a non-negative integer.');
    }
  }

  Future<Uint8List> decode(Uint8List gpxmData) async {
    final header = Header.fromBinary(gpxmData);

    if (header.originalSize > maxOutputSize) {
      throw const InvalidFormatException('Header original size exceeds allowed limit.');
    }

    final payloadLength = gpxmData.length - headerSize;
    if (payloadLength != header.compressedSize) {
      throw const InvalidFormatException('Payload length does not match header compressed size.');
    }

    final payload = Uint8List.sublistView(gpxmData, headerSize, headerSize + header.compressedSize);
    final decompressed = await _inflateRawBounded(payload, header.originalSize);

    if (!verifyCrc32(decompressed, header.checksum)) {
      throw const InvalidFormatException('Checksum verification failed.');
    }

    return decompressed;
  }

  Header inspect(Uint8List gpxmData) {
    return Header.fromBinary(gpxmData);
  }

  Future<Uint8List> _inflateRawBounded(Uint8List payload, int expectedSize) async {
    final output = Uint8List(expectedSize);
    var offset = 0;

    try {
      final stream = Stream<List<int>>.fromIterable([payload]).transform(ZLibDecoder(raw: true));
      await for (final chunk in stream) {
        if (offset + chunk.length > expectedSize) {
          throw const InvalidFormatException('Decompressed payload exceeds header original size.');
        }
        output.setRange(offset, offset + chunk.length, chunk);
        offset += chunk.length;
      }
    } on InvalidFormatException {
      rethrow;
    } catch (_) {
      throw const CompressionException('Failed to inflate GPXM payload.');
    }

    if (offset != expectedSize) {
      throw const InvalidFormatException('Decompressed length does not match header original size.');
    }

    return output;
  }
}