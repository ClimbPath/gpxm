import { verifyCrc32 } from './checksum.js';
import { CompressionError, InvalidFormatError } from './exceptions.js';
import { HEADER_SIZE, Header } from './header.js';

export const DEFAULT_MAX_OUTPUT_SIZE = 64 * 1024 * 1024;

async function inflateRawBounded(payload, expectedSize) {
    if (typeof DecompressionStream !== 'function') {
        throw new CompressionError('DecompressionStream API is not available in this environment.');
    }

    const stream = new Blob([payload]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
    const reader = stream.getReader();
    const output = new Uint8Array(expectedSize);
    let offset = 0;

    try {
        while (true) {
            const { value, done } = await reader.read();
            if (done) {
                break;
            }

            if (offset + value.byteLength > expectedSize) {
                await reader.cancel();
                throw new InvalidFormatError('Decompressed payload exceeds header original size.');
            }

            output.set(value, offset);
            offset += value.byteLength;
        }
    } catch (error) {
        if (error instanceof InvalidFormatError) {
            throw error;
        }
        throw new CompressionError('Failed to inflate GPXM payload.');
    }

    if (offset !== expectedSize) {
        throw new InvalidFormatError('Decompressed length does not match header original size.');
    }

    return output;
}

export class Decoder {
    constructor(options = {}) {
        const maxOutputSize = options.maxOutputSize ?? DEFAULT_MAX_OUTPUT_SIZE;
        if (!Number.isInteger(maxOutputSize) || maxOutputSize < 0) {
            throw new InvalidFormatError('maxOutputSize must be a non-negative integer.');
        }

        this.maxOutputSize = maxOutputSize;
    }

    async decode(gpxmData) {
        if (!(gpxmData instanceof Uint8Array)) {
            throw new InvalidFormatError('Input must be a Uint8Array.');
        }

        const header = Header.fromBinary(gpxmData);

        if (header.originalSize > this.maxOutputSize) {
            throw new InvalidFormatError('Header original size exceeds allowed limit.');
        }

        const payloadLength = gpxmData.byteLength - HEADER_SIZE;
        if (payloadLength !== header.compressedSize) {
            throw new InvalidFormatError('Payload length does not match header compressed size.');
        }

        const payload = gpxmData.subarray(HEADER_SIZE, HEADER_SIZE + header.compressedSize);
        const decompressed = await inflateRawBounded(payload, header.originalSize);

        if (!verifyCrc32(decompressed, header.checksum)) {
            throw new InvalidFormatError('Checksum verification failed.');
        }

        return decompressed;
    }

    inspect(gpxmData) {
        return Header.fromBinary(gpxmData);
    }
}