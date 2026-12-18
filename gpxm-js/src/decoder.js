import { crc32 } from './checksum.js';
import { DeltaCodec } from './delta-codec.js';
import { CompressionError, InvalidFormatError } from './exceptions.js';
import { HEADER_SIZE, HEADER_VERSION_1, HEADER_VERSION_2, Header } from './header.js';

export const DEFAULT_MAX_OUTPUT_SIZE = 67108864;

const textDecoder = new TextDecoder('utf-8', { fatal: true });

async function inflateRawBounded(payload, expectedSize) {
  if (typeof DecompressionStream === 'undefined') {
    throw new CompressionError('DecompressionStream is not supported in this runtime.');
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
        throw new InvalidFormatError('Decompressed size exceeds header original size.');
      }

      output.set(value, offset);
      offset += value.byteLength;
    }
  } catch (error) {
    if (error instanceof InvalidFormatError) {
      throw error;
    }
    throw new CompressionError('Failed to inflate GPXM payload.', error);
  }

  if (offset !== expectedSize) {
    throw new InvalidFormatError('Decompressed size does not match header original size.');
  }

  return output;
}

export class Decoder {
  constructor(maxOutputSize = DEFAULT_MAX_OUTPUT_SIZE, deltaCodec = new DeltaCodec()) {
    this.maxOutputSize = maxOutputSize;
    this.deltaCodec = deltaCodec;
  }

  inspect(gpxmData) {
    return Header.fromBinary(gpxmData);
  }

  async decodeRaw(gpxmData) {
    const header = Header.fromBinary(gpxmData);

    if (header.originalSize > this.maxOutputSize) {
      throw new InvalidFormatError('Declared original size exceeds configured maximum output limit.');
    }

    const actualPayloadSize = gpxmData.byteLength - HEADER_SIZE;
    if (actualPayloadSize !== header.compressedSize) {
      throw new InvalidFormatError('Payload length does not match header compressed size.');
    }

    const payload = gpxmData.subarray(HEADER_SIZE, HEADER_SIZE + header.compressedSize);
    const decompressed = await inflateRawBounded(payload, header.originalSize);

    if (crc32(decompressed) !== header.checksum) {
      throw new InvalidFormatError('CRC-32 checksum mismatch.');
    }

    return { header, payload: decompressed };
  }

  async decode(gpxmData) {
    const { header, payload } = await this.decodeRaw(gpxmData);

    if (header.version === HEADER_VERSION_1) {
      return payload;
    }

    const track = this.deltaCodec.decodeTrack(payload, header.flags);
    return new TextEncoder().encode(this.deltaCodec.buildGpxXml(track));
  }

  async decodeText(gpxmData) {
    const bytes = await this.decode(gpxmData);
    return textDecoder.decode(bytes);
  }

  async decodeTrack(gpxmData) {
    const { header, payload } = await this.decodeRaw(gpxmData);

    if (header.version === HEADER_VERSION_2) {
      return this.deltaCodec.decodeTrack(payload, header.flags);
    }

    return this.deltaCodec.parseGpx(textDecoder.decode(payload));
  }
}