import 'dart:convert';
import 'dart:typed_data';

import 'exceptions.dart';

class VarintOffset {
  int value;
  VarintOffset([this.value = 0]);
}

class GpxmVarint {
  static int encodeZigZag(int value) {
    return (value << 1) ^ (value >> 63);
  }

  static int decodeZigZag(int value) {
    return ((value >> 1) & 0x7FFFFFFFFFFFFFFF) ^ -(value & 1);
  }

  static void encodeUnsigned(int value, BytesBuilder target) {
    if (value < 0) {
      throw InvalidFormatException('Unsigned varint value cannot be negative.');
    }

    var n = value;
    while (n >= 0x80) {
      target.addByte((n & 0x7F) | 0x80);
      n = n >> 7;
    }

    target.addByte(n);
  }

  static int decodeUnsigned(Uint8List data, VarintOffset offset) {
    var result = 0;
    var shift = 0;

    while (true) {
      if (offset.value >= data.length) {
        throw InvalidFormatException('Unexpected end of varint stream.');
      }

      final byte = data[offset.value];
      offset.value += 1;

      if (shift > 56) {
        throw InvalidFormatException('Varint value overflows 64-bit integer.');
      }

      result |= (byte & 0x7F) << shift;

      if ((byte & 0x80) == 0) {
        return result;
      }

      shift += 7;
    }
  }

  static void encodeSigned(int value, BytesBuilder target) {
    encodeUnsigned(encodeZigZag(value), target);
  }

  static int decodeSigned(Uint8List data, VarintOffset offset) {
    return decodeZigZag(decodeUnsigned(data, offset));
  }

  static void encodeString(String value, BytesBuilder target) {
    final bytes = utf8.encode(value);
    encodeUnsigned(bytes.length, target);
    target.add(bytes);
  }

  static String decodeString(Uint8List data, VarintOffset offset) {
    final byteLength = decodeUnsigned(data, offset);
    if (byteLength < 0 || offset.value + byteLength > data.length) {
      throw InvalidFormatException('Unexpected end of string in delta payload.');
    }

    final slice = data.sublist(offset.value, offset.value + byteLength);
    offset.value += byteLength;

    try {
      return utf8.decode(slice);
    } on FormatException {
      throw InvalidFormatException('Invalid UTF-8 string in delta payload.');
    }
  }
}