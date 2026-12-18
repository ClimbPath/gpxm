import { crc32 } from './checksum.js';
import { Cleaner } from './cleaner.js';
import { DeltaCodec } from './delta-codec.js';
import { CompressionError, InvalidFormatError } from './exceptions.js';
import { HEADER_FLAGS, HEADER_SIZE, HEADER_VERSION_1, HEADER_VERSION_2, Header, MAX_UINT32 } from './header.js';

const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder('utf-8', { fatal: true });

async function deflateRaw(input) {
  if (typeof CompressionStream === 'undefined') {
    throw new CompressionError('CompressionStream is not supported in this runtime.');
  }

  try {
    const stream = new Blob([input]).stream().pipeThrough(new CompressionStream('deflate-raw'));
    const buffer = await new Response(stream).arrayBuffer();
    return new Uint8Array(buffer);
  } catch (error) {
    throw new CompressionError('Failed to deflate payload data.', error);
  }
}

export class Encoder {
  constructor(cleaner = new Cleaner(), deltaCodec = new DeltaCodec()) {
    this.cleaner = cleaner;
    this.deltaCodec = deltaCodec;
  }

  async encode(gpxData, options = null) {
    let rawBytes;
    if (typeof gpxData === 'string') {
      rawBytes = textEncoder.encode(gpxData);
    } else if (gpxData instanceof Uint8Array) {
      rawBytes = gpxData;
    } else {
      throw new InvalidFormatError('Input must be a string or Uint8Array.');
    }

    let payloadInput = rawBytes;
    if (options && options.shouldClean()) {
      const xmlText = typeof gpxData === 'string' ? gpxData : textDecoder.decode(rawBytes);
      const cleaned = this.cleaner.clean(xmlText, options);
      payloadInput = textEncoder.encode(cleaned);
    }

    return this.compressAndPack(payloadInput, HEADER_VERSION_1, HEADER_FLAGS);
  }

  async encodeV2(gpxData, includeSensors = false) {
    let xmlText;
    if (typeof gpxData === 'string') {
      xmlText = gpxData;
    } else if (gpxData instanceof Uint8Array) {
      xmlText = textDecoder.decode(gpxData);
    } else {
      throw new InvalidFormatError('Input must be a string or Uint8Array.');
    }

    const track = this.deltaCodec.parseGpx(xmlText);
    const { payload, flags } = this.deltaCodec.encodeTrack(track, includeSensors);

    return this.compressAndPack(payload, HEADER_VERSION_2, flags);
  }

  async compressAndPack(payloadInput, version, flags) {
    const originalSize = payloadInput.byteLength;
    if (originalSize > MAX_UINT32) {
      throw new InvalidFormatError('Input data exceeds maximum supported size.');
    }

    const compressed = await deflateRaw(payloadInput);
    const compressedSize = compressed.byteLength;
    if (compressedSize > MAX_UINT32) {
      throw new InvalidFormatError('Compressed payload exceeds maximum supported size.');
    }

    const checksum = crc32(payloadInput);
    const header = new Header(originalSize, compressedSize, checksum, version, flags);
    const headerBytes = header.toBinary();

    const result = new Uint8Array(HEADER_SIZE + compressedSize);
    result.set(headerBytes, 0);
    result.set(compressed, HEADER_SIZE);

    return result;
  }
}