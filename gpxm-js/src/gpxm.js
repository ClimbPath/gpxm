import { Decoder, DEFAULT_MAX_OUTPUT_SIZE } from './decoder.js';
import { Encoder } from './encoder.js';
import { Exporter } from './exporter.js';
import { HEADER_VERSION_2 } from './header.js';

export class GPXM {
  constructor({
    encoder = new Encoder(),
    decoder = null,
    exporter = new Exporter(),
    maxOutputSize = DEFAULT_MAX_OUTPUT_SIZE,
  } = {}) {
    this.encoder = encoder;
    this.decoder = decoder || new Decoder(maxOutputSize);
    this.exporter = exporter;
  }

  async encode(gpxData, options = null) {
    return this.encoder.encode(gpxData, options);
  }

  async encodeV2(gpxData, includeSensors = false) {
    return this.encoder.encodeV2(gpxData, includeSensors);
  }

  async decode(gpxmData) {
    return this.decoder.decode(gpxmData);
  }

  async decodeText(gpxmData) {
    return this.decoder.decodeText(gpxmData);
  }

  inspect(gpxmData) {
    return this.decoder.inspect(gpxmData);
  }

  async verify(gpxmData) {
    const { header } = await this.decoder.decodeRaw(gpxmData);
    return header;
  }

  async upgrade(gpxmV1Data, includeSensors = false) {
    const { header, payload } = await this.decoder.decodeRaw(gpxmV1Data);
    if (header.version === HEADER_VERSION_2) {
      return gpxmV1Data;
    }
    return this.encoder.encodeV2(payload, includeSensors);
  }

  async toGeoJson(gpxmData) {
    const track = await this.decoder.decodeTrack(gpxmData);
    return this.exporter.toGeoJson(track);
  }

  async toPolyline(gpxmData) {
    const track = await this.decoder.decodeTrack(gpxmData);
    return this.exporter.toPolyline(track);
  }

  async toCsv(gpxmData) {
    const track = await this.decoder.decodeTrack(gpxmData);
    return this.exporter.toCsv(track);
  }
}