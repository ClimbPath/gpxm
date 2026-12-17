import 'dart:typed_data';

final Uint32List _crc32Table = _buildCrc32Table();

Uint32List _buildCrc32Table() {
  final table = Uint32List(256);
  for (var i = 0; i < 256; i++) {
    var value = i;
    for (var j = 0; j < 8; j++) {
      value = (value & 1) != 0 ? (0xEDB88320 ^ (value >> 1)) : (value >> 1);
    }
    table[i] = value & 0xFFFFFFFF;
  }
  return table;
}

int crc32(Uint8List bytes) {
  var crc = 0xFFFFFFFF;
  for (var i = 0; i < bytes.length; i++) {
    crc = _crc32Table[(crc ^ bytes[i]) & 0xFF] ^ (crc >> 8);
  }
  return (crc ^ 0xFFFFFFFF) & 0xFFFFFFFF;
}

bool verifyCrc32(Uint8List bytes, int expected) {
  return crc32(bytes) == (expected & 0xFFFFFFFF);
}