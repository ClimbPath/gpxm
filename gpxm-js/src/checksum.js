const CRC32_TABLE = new Uint32Array(256);

for (let i = 0; i < 256; i++) {
    let value = i;
    for (let j = 0; j < 8; j++) {
        value = (value & 1) !== 0 ? (0xEDB88320 ^ (value >>> 1)) : (value >>> 1);
    }
    CRC32_TABLE[i] = value >>> 0;
}

export function crc32(bytes) {
    if (!(bytes instanceof Uint8Array)) {
        throw new TypeError('Input must be a Uint8Array.');
    }

    let crc = 0xFFFFFFFF;
    for (let i = 0; i < bytes.length; i++) {
        crc = CRC32_TABLE[(crc ^ bytes[i]) & 0xFF] ^ (crc >>> 8);
    }

    return (crc ^ 0xFFFFFFFF) >>> 0;
}

export function verifyCrc32(bytes, expected) {
    return crc32(bytes) === (expected >>> 0);
}