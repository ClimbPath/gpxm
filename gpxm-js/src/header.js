import { InvalidFormatError } from './exceptions.js';

export const HEADER_MAGIC = 'GPXM';
export const HEADER_MAGIC_BYTES = new Uint8Array([0x47, 0x50, 0x58, 0x4D]);
export const HEADER_VERSION = 1;
export const HEADER_FLAGS = 0;
export const HEADER_SIZE = 18;
export const MAX_UINT32 = 0xFFFFFFFF;

export class Header {
    constructor(originalSize, compressedSize, checksum, version = HEADER_VERSION, flags = HEADER_FLAGS) {
        if (!Number.isInteger(originalSize) || originalSize < 0 || originalSize > MAX_UINT32) {
            throw new InvalidFormatError('Original size exceeds uint32 range.');
        }

        if (!Number.isInteger(compressedSize) || compressedSize < 0 || compressedSize > MAX_UINT32) {
            throw new InvalidFormatError('Compressed size exceeds uint32 range.');
        }

        if (!Number.isInteger(checksum) || checksum < 0 || checksum > MAX_UINT32) {
            throw new InvalidFormatError('Checksum exceeds uint32 range.');
        }

        this.version = version;
        this.flags = flags;
        this.originalSize = originalSize;
        this.compressedSize = compressedSize;
        this.checksum = checksum >>> 0;

        Object.freeze(this);
    }

    toBinary() {
        const buffer = new Uint8Array(HEADER_SIZE);
        buffer.set(HEADER_MAGIC_BYTES, 0);

        const view = new DataView(buffer.buffer);
        view.setUint8(4, this.version);
        view.setUint8(5, this.flags);
        view.setUint32(6, this.originalSize, false);
        view.setUint32(10, this.compressedSize, false);
        view.setUint32(14, this.checksum, false);

        return buffer;
    }

    static fromBinary(bytes) {
        if (!(bytes instanceof Uint8Array)) {
            throw new InvalidFormatError('Input must be a Uint8Array.');
        }

        if (bytes.byteLength < HEADER_SIZE) {
            throw new InvalidFormatError('Input is shorter than the 18-byte GPXM header.');
        }

        for (let i = 0; i < 4; i++) {
            if (bytes[i] !== HEADER_MAGIC_BYTES[i]) {
                throw new InvalidFormatError('Invalid GPXM magic bytes.');
            }
        }

        const view = new DataView(bytes.buffer, bytes.byteOffset, HEADER_SIZE);
        const version = view.getUint8(4);
        const flags = view.getUint8(5);
        const originalSize = view.getUint32(6, false);
        const compressedSize = view.getUint32(10, false);
        const checksum = view.getUint32(14, false);

        if (version !== HEADER_VERSION) {
            throw new InvalidFormatError(`Unsupported GPXM version: ${version}.`);
        }

        if (flags !== HEADER_FLAGS) {
            throw new InvalidFormatError(`Unsupported GPXM flags: ${flags}.`);
        }

        return new Header(originalSize, compressedSize, checksum, version, flags);
    }
}