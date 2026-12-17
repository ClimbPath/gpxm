import { crc32 } from './checksum.js';
import { Cleaner } from './cleaner.js';
import { CompressionError, InvalidFormatError } from './exceptions.js';
import { HEADER_SIZE, Header, MAX_UINT32 } from './header.js';

const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder('utf-8', { fatal: true });

function normalizeInput(input) {
    if (typeof input === 'string') {
        return textEncoder.encode(input);
    }

    if (input instanceof Uint8Array) {
        return input;
    }

    throw new InvalidFormatError('Input must be a string or Uint8Array.');
}

async function deflateRaw(bytes) {
    if (typeof CompressionStream !== 'function') {
        throw new CompressionError('CompressionStream API is not available in this environment.');
    }

    let compressedBuffer;
    try {
        const stream = new Blob([bytes]).stream().pipeThrough(new CompressionStream('deflate-raw'));
        compressedBuffer = await new Response(stream).arrayBuffer();
    } catch {
        throw new CompressionError('Failed to deflate GPX data.');
    }

    return new Uint8Array(compressedBuffer);
}

export class Encoder {
    constructor(cleaner = null) {
        this.cleaner = cleaner ?? new Cleaner();
    }

    async encode(gpxData, options = null) {
        let rawBytes = normalizeInput(gpxData);

        if (options !== null && options.shouldClean()) {
            const xmlText = typeof gpxData === 'string' ? gpxData : textDecoder.decode(rawBytes);
            const cleaned = this.cleaner.clean(xmlText, options);
            rawBytes = textEncoder.encode(cleaned);
        }

        if (rawBytes.byteLength > MAX_UINT32) {
            throw new InvalidFormatError('Input GPX data exceeds maximum supported size.');
        }

        const compressed = await deflateRaw(rawBytes);

        if (compressed.byteLength > MAX_UINT32) {
            throw new InvalidFormatError('Compressed payload exceeds maximum supported size.');
        }

        const checksum = crc32(rawBytes);
        const header = new Header(rawBytes.byteLength, compressed.byteLength, checksum);
        const headerBytes = header.toBinary();

        const result = new Uint8Array(HEADER_SIZE + compressed.byteLength);
        result.set(headerBytes, 0);
        result.set(compressed, HEADER_SIZE);

        return result;
    }
}