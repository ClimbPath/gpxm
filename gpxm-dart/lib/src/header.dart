import 'dart:typed_data';

import 'exceptions.dart';

const String headerMagic = 'GPXM';
final Uint8List headerMagicBytes = Uint8List.fromList([0x47, 0x50, 0x58, 0x4D]);
const int headerVersion = 1;
const int headerFlags = 0;
const int headerSize = 18;
const int maxUint32 = 0xFFFFFFFF;

final class Header {
  final int version;
  final int flags;
  final int originalSize;
  final int compressedSize;
  final int checksum;

  Header({
    required this.originalSize,
    required this.compressedSize,
    required this.checksum,
    this.version = headerVersion,
    this.flags = headerFlags,
  }) {
    if (originalSize < 0 || originalSize > maxUint32) {
      throw const InvalidFormatException('Original size exceeds uint32 range.');
    }
    if (compressedSize < 0 || compressedSize > maxUint32) {
      throw const InvalidFormatException('Compressed size exceeds uint32 range.');
    }
    if (checksum < 0 || checksum > maxUint32) {
      throw const InvalidFormatException('Checksum exceeds uint32 range.');
    }
    if (version != headerVersion) {
      throw InvalidFormatException('Unsupported GPXM version: $version.');
    }
    if (flags != headerFlags) {
      throw InvalidFormatException('Unsupported GPXM flags: $flags.');
    }
  }

  Uint8List toBinary() {
    final buffer = Uint8List(headerSize);
    buffer.setRange(0, 4, headerMagicBytes);

    final view = ByteData.sublistView(buffer);
    view.setUint8(4, version);
    view.setUint8(5, flags);
    view.setUint32(6, originalSize, Endian.big);
    view.setUint32(10, compressedSize, Endian.big);
    view.setUint32(14, checksum & maxUint32, Endian.big);

    return buffer;
  }

  factory Header.fromBinary(Uint8List bytes) {
    if (bytes.length < headerSize) {
      throw const InvalidFormatException('Input is shorter than the 18-byte GPXM header.');
    }

    for (var i = 0; i < 4; i++) {
      if (bytes[i] != headerMagicBytes[i]) {
        throw const InvalidFormatException('Invalid GPXM magic bytes.');
      }
    }

    final view = ByteData.sublistView(bytes, 0, headerSize);
    final version = view.getUint8(4);
    final flags = view.getUint8(5);
    final originalSize = view.getUint32(6, Endian.big);
    final compressedSize = view.getUint32(10, Endian.big);
    final checksum = view.getUint32(14, Endian.big);

    return Header(
      originalSize: originalSize,
      compressedSize: compressedSize,
      checksum: checksum,
      version: version,
      flags: flags,
    );
  }
}