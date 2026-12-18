import 'dart:typed_data';

import 'exceptions.dart';

class GpxmHeader {
  static const String magic = 'GPXM';
  static const int version1 = 0x01;
  static const int version2 = 0x02;
  static const int defaultVersion = version1;
  static const int defaultFlags = 0x00;
  static const int flagDelta = 0x01;
  static const int flagEle = 0x02;
  static const int flagTime = 0x04;
  static const int flagSensors = 0x08;
  static const int size = 18;
  static const int maxUint32 = 4294967295;

  final int originalSize;
  final int compressedSize;
  final int checksum;
  final int version;
  final int flags;

  GpxmHeader({
    required this.originalSize,
    required this.compressedSize,
    required int checksum,
    this.version = version1,
    this.flags = defaultFlags,
  }) : checksum = checksum & 0xFFFFFFFF {
    if (version != version1 && version != version2) {
      throw InvalidFormatException('Unsupported GPXM version: $version');
    }

    if (version == version1 && flags != 0) {
      final hex = flags.toRadixString(16).toUpperCase().padLeft(2, '0');
      throw InvalidFormatException(
        'Unsupported GPXM flags for version 1: 0x$hex',
      );
    }

    if (version == version2 && (flags & ~0x0F) != 0) {
      final hex = flags.toRadixString(16).toUpperCase().padLeft(2, '0');
      throw InvalidFormatException(
        'Unsupported GPXM flags for version 2: 0x$hex',
      );
    }

    if (originalSize < 0 || originalSize > maxUint32) {
      throw InvalidFormatException('Original size is out of uint32 range.');
    }

    if (compressedSize < 0 || compressedSize > maxUint32) {
      throw InvalidFormatException('Compressed size is out of uint32 range.');
    }
  }

  Uint8List toBinary() {
    final buffer = Uint8List(size);
    final view = ByteData.sublistView(buffer);

    for (var i = 0; i < 4; i++) {
      buffer[i] = magic.codeUnitAt(i);
    }

    view.setUint8(4, version);
    view.setUint8(5, flags);
    view.setUint32(6, originalSize, Endian.big);
    view.setUint32(10, compressedSize, Endian.big);
    view.setUint32(14, checksum, Endian.big);

    return buffer;
  }

  factory GpxmHeader.fromBinary(Uint8List data) {
    if (data.length < size) {
      throw InvalidFormatException(
        'Input is shorter than the 18-byte GPXM header.',
      );
    }

    final parsedMagic = String.fromCharCodes(data.sublist(0, 4));
    if (parsedMagic != magic) {
      throw InvalidFormatException('Invalid GPXM magic bytes.');
    }

    final view = ByteData.sublistView(data, 0, size);
    return GpxmHeader(
      version: view.getUint8(4),
      flags: view.getUint8(5),
      originalSize: view.getUint32(6, Endian.big),
      compressedSize: view.getUint32(10, Endian.big),
      checksum: view.getUint32(14, Endian.big),
    );
  }
}