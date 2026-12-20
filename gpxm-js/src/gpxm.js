import { DEFAULT_MAX_OUTPUT_SIZE, Decoder } from './decoder.js';
import { Encoder } from './encoder.js';
import { Exporter } from './exporter.js';
import { HEADER_SIZE, HEADER_VERSION_2 } from './header.js';

export class GPXM {
  static VERSION = '2.0.0';

  constructor(
    maxOutputSize = DEFAULT_MAX_OUTPUT_SIZE,
    encoder = new Encoder(),
    decoder = new Decoder(maxOutputSize),
    exporter = new Exporter()
  ) {
    this.encoder = encoder;
    this.decoder = decoder;
    this.exporter = exporter;
  }

  async encode(gpxData, level = Encoder.DEFAULT_LEVEL, options = null) {
    return this.encoder.encode(gpxData, level, options);
  }

  async encodeV2(gpxData, level = Encoder.DEFAULT_LEVEL, options = false) {
    return this.encoder.encodeV2(gpxData, level, options);
  }

  async decode(gpxmData) {
    return this.decoder.decode(gpxmData);
  }

  inspect(gpxmData) {
    return this.decoder.inspect(gpxmData);
  }

  async verify(gpxmData) {
    const { header } = await this.decoder.decodeRaw(gpxmData);
    return header;
  }

  async upgrade(gpxmData, level = Encoder.DEFAULT_LEVEL, options = false) {
    const { header, payload } = await this.decoder.decodeRaw(gpxmData);
    if (header.version === HEADER_VERSION_2) {
      return gpxmData instanceof Uint8Array ? gpxmData : new Uint8Array(gpxmData);
    }
    return this.encoder.encodeV2(payload, level, options);
  }

  async stats(gpxmData) {
    const { header } = await this.decoder.decodeRaw(gpxmData);
    const track = await this.decoder.decodeTrack(gpxmData);
    const points = track.points || [];
    const count = points.length;

    let distanceMeters = 0;
    let minLat = null;
    let maxLat = null;
    let minLon = null;
    let maxLon = null;
    let minEle = null;
    let maxEle = null;
    let eleGain = 0;
    let eleLoss = 0;
    let prevEle = null;
    let startTime = null;
    let endTime = null;
    const sensorBuckets = { hr: [], cad: [], power: [], atemp: [] };

    for (let i = 0; i < count; i++) {
      const pt = points[i];
      const lat = Number(pt.lat);
      const lon = Number(pt.lon);

      minLat = minLat === null ? lat : Math.min(minLat, lat);
      maxLat = maxLat === null ? lat : Math.max(maxLat, lat);
      minLon = minLon === null ? lon : Math.min(minLon, lon);
      maxLon = maxLon === null ? lon : Math.max(maxLon, lon);

      if (i > 0) {
        const prev = points[i - 1];
        distanceMeters += this.haversine(Number(prev.lat), Number(prev.lon), lat, lon);
      }

      if (pt.ele != null) {
        const ele = Number(pt.ele);
        minEle = minEle === null ? ele : Math.min(minEle, ele);
        maxEle = maxEle === null ? ele : Math.max(maxEle, ele);
        if (prevEle !== null) {
          const diff = ele - prevEle;
          if (diff > 0) eleGain += diff;
          else if (diff < 0) eleLoss += Math.abs(diff);
        }
        prevEle = ele;
      }

      if (pt.time != null) {
        const ts = Number(pt.time);
        startTime = startTime === null ? ts : Math.min(startTime, ts);
        endTime = endTime === null ? ts : Math.max(endTime, ts);
      }

      for (const key of ['hr', 'cad', 'power', 'atemp']) {
        if (pt[key] != null) sensorBuckets[key].push(Number(pt[key]));
      }
    }

    const durationSeconds =
      startTime !== null && endTime !== null ? Math.max(0, endTime - startTime) : null;

    const sensors = {};
    for (const key of ['hr', 'cad', 'power', 'atemp']) {
      const vals = sensorBuckets[key];
      if (vals.length > 0) {
        let min = vals[0];
        let max = vals[0];
        let sum = 0;
        for (const v of vals) {
          if (v < min) min = v;
          if (v > max) max = v;
          sum += v;
        }
        sensors[key] = {
          min,
          max,
          avg: Math.round((sum / vals.length) * 10) / 10,
        };
      }
    }

    return {
      version: header.version,
      flags: `0x${header.flags.toString(16).toUpperCase().padStart(2, '0')}`,
      originalSize: header.originalSize,
      compressedSize: header.compressedSize,
      totalSize: header.compressedSize + HEADER_SIZE,
      crc32: header.checksum.toString(16).toUpperCase().padStart(8, '0'),
      creator: track.creator || '',
      name: track.name || '',
      type: track.type || '',
      points: count,
      distanceKm: Math.round((distanceMeters / 1000) * 1000) / 1000,
      bounds: count > 0 ? { minLat, maxLat, minLon, maxLon } : null,
      elevation:
        minEle !== null
          ? {
              min: Math.round(minEle * 100) / 100,
              max: Math.round(maxEle * 100) / 100,
              gain: Math.round(eleGain * 100) / 100,
              loss: Math.round(eleLoss * 100) / 100,
            }
          : null,
      time:
        startTime !== null
          ? {
              start: new Date(startTime * 1000).toISOString().replace('.000Z', 'Z'),
              end: new Date(endTime * 1000).toISOString().replace('.000Z', 'Z'),
              durationSeconds,
            }
          : null,
      sensors,
    };
  }

  async toGeoJson(gpxmData) {
    return this.exporter.toGeoJson(await this.decoder.decodeTrack(gpxmData));
  }

  async toPolyline(gpxmData) {
    return this.exporter.toPolyline(await this.decoder.decodeTrack(gpxmData));
  }

  async toCsv(gpxmData) {
    return this.exporter.toCsv(await this.decoder.decodeTrack(gpxmData));
  }

  static versionInfo() {
    const runtime =
      typeof process !== 'undefined' && process.versions?.node
        ? `Node.js ${process.versions.node}`
        : 'Browser';
    return {
      name: 'gpxm',
      version: GPXM.VERSION,
      implementation: 'gpxm-js',
      runtime,
      formats: ['1.0', '2.0'],
    };
  }

  haversine(lat1, lon1, lat2, lon2) {
    const r = 6371000;
    const p1 = (lat1 * Math.PI) / 180;
    const p2 = (lat2 * Math.PI) / 180;
    const dp = ((lat2 - lat1) * Math.PI) / 180;
    const dl = ((lon2 - lon1) * Math.PI) / 180;
    const a =
      Math.sin(dp / 2) * Math.sin(dp / 2) +
      Math.cos(p1) * Math.cos(p2) * Math.sin(dl / 2) * Math.sin(dl / 2);
    return 2 * r * Math.asin(Math.min(1, Math.sqrt(a)));
  }
}