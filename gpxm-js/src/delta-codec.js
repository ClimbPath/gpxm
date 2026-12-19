import { InvalidFormatError } from './exceptions.js';
import { FLAG_DELTA, FLAG_ELE, FLAG_SENSORS, FLAG_TIME } from './header.js';
import { Options } from './options.js';

const COORD_SCALE = 10000000;
const ELE_SCALE = 100;
const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder();

export class DeltaCodec {
  encodeTrack(track, options = false) {
    const opts =
      options instanceof Options
        ? options
        : new Options({ includeEle: true, includeTime: true, includeSensors: Boolean(options) });

    const points = track.points || [];
    const count = points.length;

    const lats = points.map((p) => p.lat);
    const lons = points.map((p) => p.lon);
    const eles = points.map((p) => p.ele ?? null);
    const times = points.map((p) => p.time ?? null);
    const hrs = points.map((p) => p.hr ?? null);
    const cads = points.map((p) => p.cad ?? null);
    const powers = points.map((p) => p.power ?? null);
    const atemps = points.map((p) => p.atemp ?? null);

    const hasEle = opts.includeEle && this.hasAnyValue(eles);
    const hasTime = opts.includeTime && this.hasAnyValue(times);

    const keepHr = opts.includeSensors && !opts.stripExtensions && !opts.removeHeartRate;
    const keepCad = opts.includeSensors && !opts.stripExtensions && !opts.removeCadence;
    const keepPower = opts.includeSensors && !opts.stripExtensions && !opts.removePower;
    const keepAtemp = opts.includeSensors && !opts.stripExtensions && !opts.removeTemperature;

    const hasHr = keepHr && this.hasAnyValue(hrs);
    const hasCad = keepCad && this.hasAnyValue(cads);
    const hasPower = keepPower && this.hasAnyValue(powers);
    const hasAtemp = keepAtemp && this.hasAnyValue(atemps);
    const hasSensors = hasHr || hasCad || hasPower || hasAtemp;

    let flags = FLAG_DELTA;
    if (hasEle) flags |= FLAG_ELE;
    if (hasTime) flags |= FLAG_TIME;
    if (hasSensors) flags |= FLAG_SENSORS;

    const out = [];
    this.writeUvarint(out, count);
    this.writeString(out, track.creator || '');
    this.writeString(out, track.name || '');
    this.writeString(out, track.type || '');

    this.writeDeltaColumn(out, lats, COORD_SCALE);
    this.writeDeltaColumn(out, lons, COORD_SCALE);

    if (hasEle) this.writeOptionalDeltaColumn(out, eles, count, ELE_SCALE);
    if (hasTime) this.writeOptionalDeltaColumn(out, times, count, 1);
    if (hasSensors) {
      this.writeOptionalDeltaColumn(out, hasHr ? hrs : [], count, 1);
      this.writeOptionalDeltaColumn(out, hasCad ? cads : [], count, 1);
      this.writeOptionalDeltaColumn(out, hasPower ? powers : [], count, 1);
      this.writeOptionalDeltaColumn(out, hasAtemp ? atemps : [], count, 1);
    }

    return [new Uint8Array(out), flags];
  }

  decodeTrack(payload, flags) {
    const data = payload instanceof Uint8Array ? payload : new Uint8Array(payload);
    const state = { offset: 0 };

    const count = this.readUvarint(data, state);
    const creator = this.readString(data, state);
    const name = this.readString(data, state);
    const type = this.readString(data, state);

    const lats = this.readDeltaColumn(data, state, count, COORD_SCALE);
    const lons = this.readDeltaColumn(data, state, count, COORD_SCALE);

    const eles =
      (flags & FLAG_ELE) !== 0
        ? this.readOptionalDeltaColumn(data, state, count, ELE_SCALE)
        : new Array(count).fill(null);

    const times =
      (flags & FLAG_TIME) !== 0
        ? this.readOptionalDeltaColumn(data, state, count, 1)
        : new Array(count).fill(null);

    let hrs;
    let cads;
    let powers;
    let atemps;

    if ((flags & FLAG_SENSORS) !== 0) {
      hrs = this.readOptionalDeltaColumn(data, state, count, 1);
      cads = this.readOptionalDeltaColumn(data, state, count, 1);
      powers = this.readOptionalDeltaColumn(data, state, count, 1);
      atemps = this.readOptionalDeltaColumn(data, state, count, 1);
    } else {
      hrs = new Array(count).fill(null);
      cads = new Array(count).fill(null);
      powers = new Array(count).fill(null);
      atemps = new Array(count).fill(null);
    }

    const points = new Array(count);
    for (let i = 0; i < count; i++) {
      points[i] = {
        lat: lats[i],
        lon: lons[i],
        ele: eles[i],
        time: times[i],
        hr: hrs[i],
        cad: cads[i],
        power: powers[i],
        atemp: atemps[i],
      };
    }

    return { creator, name, type, points };
  }

  parseGpx(xml) {
    const gpxMatch = xml.match(/<gpx\b([^>]*)>/i);
    if (!gpxMatch) {
      throw new InvalidFormatError('Invalid GPX XML payload.');
    }

    const creator = this.getAttr(gpxMatch[1], 'creator');
    let name = '';
    let type = '';

    const trkMatch = xml.match(/<trk\b[^>]*>([\s\S]*?)<\/trk>/i);
    if (trkMatch) {
      const head = trkMatch[1].split(/<trkseg\b/i)[0] || '';
      name = this.extractTagText(head, ['name']) || '';
      type = this.extractTagText(head, ['type']) || '';
    }

    const points = [];
    const ptRe = /<trkpt\b([^>]*)(?:\/>|>([\s\S]*?)<\/trkpt>)/gi;
    let m;
    while ((m = ptRe.exec(xml)) !== null) {
      const lat = Number(this.getAttr(m[1], 'lat'));
      const lon = Number(this.getAttr(m[1], 'lon'));
      const body = m[2] || '';

      const eleText = this.extractTagText(body, ['ele']);
      const timeText = this.extractTagText(body, ['time']);
      const hrText = this.extractTagText(body, ['hr']);
      const cadText = this.extractTagText(body, ['cad', 'cadence']);
      const powerText = this.extractTagText(body, ['power', 'PowerInWatts']);
      const atempText = this.extractTagText(body, ['atemp', 'temp']);

      const parsedTime = timeText ? Math.floor(Date.parse(timeText) / 1000) : NaN;

      points.push({
        lat,
        lon,
        ele: eleText !== null && eleText !== '' && !Number.isNaN(Number(eleText)) ? Number(eleText) : null,
        time: Number.isFinite(parsedTime) ? parsedTime : null,
        hr: hrText !== null && hrText !== '' && !Number.isNaN(Number(hrText)) ? Math.round(Number(hrText)) : null,
        cad: cadText !== null && cadText !== '' && !Number.isNaN(Number(cadText)) ? Math.round(Number(cadText)) : null,
        power: powerText !== null && powerText !== '' && !Number.isNaN(Number(powerText)) ? Math.round(Number(powerText)) : null,
        atemp: atempText !== null && atempText !== '' && !Number.isNaN(Number(atempText)) ? Math.round(Number(atempText)) : null,
      });
    }

    return { creator, name, type, points };
  }

  buildGpxXml(track) {
    const creator = this.escapeXml(track.creator || 'GPXM');
    const name = this.escapeXml(track.name || '');
    const type = this.escapeXml(track.type || '');
    const lines = [
      '<?xml version="1.0" encoding="UTF-8"?>',
      `<gpx version="1.1" creator="${creator}" xmlns="http://www.topografix.com/GPX/1/1" xmlns:gpxtpx="http://www.garmin.com/xmlschemas/TrackPointExtension/v1">`,
      '  <trk>',
    ];
    if (name) lines.push(`    <name>${name}</name>`);
    if (type) lines.push(`    <type>${type}</type>`);
    lines.push('    <trkseg>');

    for (const pt of track.points || []) {
      const lat = Number(pt.lat).toFixed(7);
      const lon = Number(pt.lon).toFixed(7);
      const hasSensors = pt.hr != null || pt.cad != null || pt.power != null || pt.atemp != null;

      if (pt.ele == null && pt.time == null && !hasSensors) {
        lines.push(`      <trkpt lat="${lat}" lon="${lon}"/>`);
        continue;
      }

      lines.push(`      <trkpt lat="${lat}" lon="${lon}">`);
      if (pt.ele != null) {
        lines.push(`        <ele>${Number(pt.ele.toFixed(2))}</ele>`);
      }
      if (pt.time != null) {
        const iso = new Date(pt.time * 1000).toISOString().replace('.000Z', 'Z');
        lines.push(`        <time>${iso}</time>`);
      }
      if (hasSensors) {
        lines.push('        <extensions>');
        if (pt.power != null) lines.push(`          <power>${Math.round(pt.power)}</power>`);
        if (pt.hr != null || pt.cad != null || pt.atemp != null) {
          lines.push('          <gpxtpx:TrackPointExtension>');
          if (pt.hr != null) lines.push(`            <gpxtpx:hr>${Math.round(pt.hr)}</gpxtpx:hr>`);
          if (pt.cad != null) lines.push(`            <gpxtpx:cad>${Math.round(pt.cad)}</gpxtpx:cad>`);
          if (pt.atemp != null) lines.push(`            <gpxtpx:atemp>${Math.round(pt.atemp)}</gpxtpx:atemp>`);
          lines.push('          </gpxtpx:TrackPointExtension>');
        }
        lines.push('        </extensions>');
      }
      lines.push('      </trkpt>');
    }

    lines.push('    </trkseg>', '  </trk>', '</gpx>', '');
    return lines.join('\n');
  }

  hasAnyValue(values) {
    for (let i = 0; i < values.length; i++) {
      if (values[i] !== null && values[i] !== undefined) return true;
    }
    return false;
  }

  writeUvarint(out, value) {
    let v = BigInt(value);
    if (v < 0n) throw new InvalidFormatError('Unsigned varint cannot be negative.');
    while (v >= 0x80n) {
      out.push(Number((v & 0x7fn) | 0x80n));
      v >>= 7n;
    }
    out.push(Number(v));
  }

  readUvarint(data, state) {
    let result = 0n;
    let shift = 0n;
    while (true) {
      if (state.offset >= data.length || shift >= 64n) {
        throw new InvalidFormatError('Malformed varint in GPXM payload.');
      }
      const byte = BigInt(data[state.offset++]);
      result |= (byte & 0x7fn) << shift;
      if ((byte & 0x80n) === 0n) return Number(result);
      shift += 7n;
    }
  }

  writeSvarint(out, value) {
    const v = BigInt(value);
    const zigzag = (v << 1n) ^ (v >> 63n);
    this.writeUvarint(out, zigzag & 0xffffffffffffffffn);
  }

  readSvarint(data, state) {
    const u = BigInt(this.readUvarint(data, state));
    return Number((u >> 1n) ^ -(u & 1n));
  }

  writeString(out, str) {
    const bytes = textEncoder.encode(str || '');
    this.writeUvarint(out, bytes.length);
    for (let i = 0; i < bytes.length; i++) out.push(bytes[i]);
  }

  readString(data, state) {
    const len = this.readUvarint(data, state);
    if (state.offset + len > data.length) {
      throw new InvalidFormatError('Unexpected end of payload reading string.');
    }
    const str = textDecoder.decode(data.subarray(state.offset, state.offset + len));
    state.offset += len;
    return str;
  }

  writeDeltaColumn(out, values, scale) {
    let prev = 0;
    for (let i = 0; i < values.length; i++) {
      const scaled = Math.round(Number(values[i]) * scale);
      this.writeSvarint(out, scaled - prev);
      prev = scaled;
    }
  }

  readDeltaColumn(data, state, count, scale) {
    const out = new Array(count);
    let prev = 0;
    for (let i = 0; i < count; i++) {
      const val = prev + this.readSvarint(data, state);
      prev = val;
      out[i] = scale === 1 ? val : val / scale;
    }
    return out;
  }

  writeOptionalDeltaColumn(out, values, count, scale) {
    const bitmapLen = Math.ceil(count / 8);
    const bitmap = new Uint8Array(bitmapLen);
    const deltas = [];
    let prev = 0;

    for (let i = 0; i < count; i++) {
      const v = values[i];
      if (v === null || v === undefined) continue;
      bitmap[i >> 3] |= 1 << (i & 7);
      const scaled = Math.round(Number(v) * scale);
      this.writeSvarint(deltas, scaled - prev);
      prev = scaled;
    }

    for (let i = 0; i < bitmap.length; i++) out.push(bitmap[i]);
    for (let i = 0; i < deltas.length; i++) out.push(deltas[i]);
  }

  readOptionalDeltaColumn(data, state, count, scale) {
    const bitmapLen = Math.ceil(count / 8);
    if (state.offset + bitmapLen > data.length) {
      throw new InvalidFormatError('Unexpected end of payload reading presence bitmap.');
    }
    const bitmap = data.subarray(state.offset, state.offset + bitmapLen);
    state.offset += bitmapLen;

    const out = new Array(count);
    let prev = 0;
    for (let i = 0; i < count; i++) {
      if ((bitmap[i >> 3] & (1 << (i & 7))) === 0) {
        out[i] = null;
        continue;
      }
      const val = prev + this.readSvarint(data, state);
      prev = val;
      out[i] = scale === 1 ? val : val / scale;
    }
    return out;
  }

  getAttr(tagAttrs, name) {
    const match = tagAttrs.match(new RegExp(`${name}\\s*=\\s*["']([^"']*)["']`));
    return match ? match[1] : '';
  }

  extractTagText(block, localNames) {
    for (const name of localNames) {
      const re = new RegExp(`<(?:[\\w-]+:)?${name}\\b[^>]*>([^<]*)<\\/(?:[\\w-]+:)?${name}>`, 'i');
      const m = block.match(re);
      if (m) return m[1].trim();
    }
    return null;
  }

  escapeXml(str) {
    return String(str)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&apos;');
  }
}