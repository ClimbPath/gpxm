import { InvalidFormatError } from './exceptions.js';

export const HEADER_MAGIC = 'GPXM';
export const HEADER_VERSION_1 = 0x01;
export const HEADER_VERSION_2 = 0x02;
export const HEADER_VERSION = HEADER_VERSION_1;
export const HEADER_FLAGS = 0x00;
export const FLAG_DELTA = 0x01;
export const FLAG_ELE = 0x02;
export const FLAG_TIME = 0x04;
export const FLAG_SENSORS = 0x08;
export const HEADER_SIZE = 18;
export const MAX_UINT32 = 4294967295;

export class Header {
  constructor(
    originalSize,
    compressedSize,
    checksum,
    version = HEADER_VERSION_1,
    flags = HEADER_FLAGS
  ) {
    if (version !== HEADER_VERSION_1 && version !== HEADER_VERSION_2) {
      throw new InvalidFormatError(`Unsupported GPXM version: ${version}`);
    }

    if (version === HEADER_VERSION_1 && flags !== 0) {
      throw new InvalidFormatError(
        `Unsupported GPXM flags for version 1: 0x${flags.toString(16).toUpperCase().padStart(2, '0')}`
      );
    }

    if (version === HEADER_VERSION_2 && (flags & ~0x0f) !== 0) {
      throw new InvalidFormatError(
        `Unsupported GPXM flags for version 2: 0x${flags.toString(16).toUpperCase().padStart(2, '0')}`
      );
    }

    if (!Number.isInteger(originalSize) || originalSize < 0 || originalSize > MAX_UINT32) {
      throw new InvalidFormatError('Original size is out of uint32 range.');
    }

    if (!Number.isInteger(compressedSize) || compressedSize < 0 || compressedSize > MAX_UINT32) {
      throw new InvalidFormatError('Compressed size is out of uint32 range.');
    }

    this.originalSize = originalSize;
    this.compressedSize = compressedSize;
    this.checksum = checksum >>> 0;
    this.version = version;
    this.flags = flags;
  }

  toBinary() {
    const buffer = new Uint8Array(HEADER_SIZE);
    const view = new DataView(buffer.buffer);

    for (let i = 0; i < 4; i++) {
      buffer[i] = HEADER_MAGIC.charCodeAt(i);
    }

    view.setUint8(4, this.version);
    view.setUint8(5, this.flags);
    view.setUint32(6, this.originalSize, false);
    view.setUint32(10, this.compressedSize, false);
    view.setUint32(14, this.checksum, false);

    return buffer;
  }

  static fromBinary(data) {
    if (!(data instanceof Uint8Array) || data.byteLength < HEADER_SIZE) {
      throw new InvalidFormatError('Input is shorter than the 18-byte GPXM header.');
    }

    const view = new DataView(data.buffer, data.byteOffset, HEADER_SIZE);
    const magic = String.fromCharCode(data[0], data[1], data[2], data[3]);

    if (magic !== HEADER_MAGIC) {
      throw new InvalidFormatError('Invalid GPXM magic bytes.');
    }

    const version = view.getUint8(4);
    const flags = view.getUint8(5);
    const originalSize = view.getUint32(6, false);
    const compressedSize = view.getUint32(10, false);
    const checksum = view.getUint32(14, false);

    return new Header(originalSize, compressedSize, checksum, version, flags);
  }
}