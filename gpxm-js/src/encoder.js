import { crc32 } from './checksum.js';
import { Cleaner } from './cleaner.js';
import { DeltaCodec } from './delta-codec.js';
import { CompressionError, InvalidFormatError } from './exceptions.js';
import {
  HEADER_FLAGS,
  HEADER_VERSION_1,
  HEADER_VERSION_2,
  Header,
  MAX_UINT32,
} from './header.js';
import { Options } from './options.js';

const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder();

export class Encoder {
  static DEFAULT_LEVEL = 6;

  constructor(cleaner = new Cleaner(), deltaCodec = new DeltaCodec()) {
    this.cleaner = cleaner;
    this.deltaCodec = deltaCodec;
  }

  async encode(gpxData, level = Encoder.DEFAULT_LEVEL, options = null) {
    this.assertValidLevel(level);
    const opts = options ?? Options.preserve();
    const rawBytes = this.toBytes(gpxData);
    const payload = opts.shouldClean()
      ? textEncoder.encode(this.cleaner.clean(textDecoder.decode(rawBytes), opts))
      : rawBytes;
    return this.compressAndPack(payload, level, HEADER_VERSION_1, HEADER_FLAGS);
  }

  async encodeV2(gpxData, level = Encoder.DEFAULT_LEVEL, options = false) {
    this.assertValidLevel(level);
    const opts =
      options instanceof Options
        ? options
        : new Options({ includeEle: true, includeTime: true, includeSensors: Boolean(options) });

    const rawBytes = this.toBytes(gpxData);
    const xml = textDecoder.decode(rawBytes);
    const track = this.deltaCodec.parseGpx(xml);
    const [payload, flags] = this.deltaCodec.encodeTrack(track, opts);
    return this.compressAndPack(payload, level, HEADER_VERSION_2, flags);
  }

  async compressAndPack(payload, level, version, flags) {
    if (payload.length > MAX_UINT32) {
      throw new InvalidFormatError('Input data exceeds maximum supported size.');
    }
    const compressed = await this.deflateRaw(payload, level);
    if (compressed.length > MAX_UINT32) {
      throw new InvalidFormatError('Compressed payload exceeds maximum supported size.');
    }
    const checksum = crc32(payload);
    const header = new Header(payload.length, compressed.length, checksum, version, flags);
    const headerBytes = header.toBinary();
    const out = new Uint8Array(headerBytes.length + compressed.length);
    out.set(headerBytes, 0);
    out.set(compressed, headerBytes.length);
    return out;
  }

  async deflateRaw(inputBytes, level) {
    try {
      if (typeof globalThis.CompressionStream === 'function') {
        const stream = new Blob([inputBytes])
          .stream()
          .pipeThrough(new globalThis.CompressionStream('deflate-raw'));
        const buf = await new Response(stream).arrayBuffer();
        return new Uint8Array(buf);
      }
      const { deflateRawSync } = await import('node:zlib');
      return new Uint8Array(deflateRawSync(inputBytes, { level }));
    } catch {
      throw new CompressionError('Failed to deflate GPXM payload.');
    }
  }

  toBytes(input) {
    if (input instanceof Uint8Array) return input;
    if (typeof input === 'string') return textEncoder.encode(input);
    return new Uint8Array(input);
  }

  assertValidLevel(level) {
    if (!Number.isInteger(level) || level < 0 || level > 9) {
      throw new InvalidFormatError('Compression level must be between 0 and 9.');
    }
  }
}