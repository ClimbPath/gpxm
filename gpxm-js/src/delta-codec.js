import { InvalidFormatError } from './exceptions.js';
import { FLAG_DELTA, FLAG_ELE, FLAG_SENSORS, FLAG_TIME } from './header.js';
import {
  decodeSigned,
  decodeString,
  decodeUnsigned,
  encodeSigned,
  encodeString,
  encodeUnsigned,
} from './varint.js';

const LAT_LON_SCALE = 10000000;
const ELE_SCALE = 10;
const TEMP_SCALE = 10;

const TRACK_POINT_EXT_NAMESPACES = new Set([
  'http://www.garmin.com/xmlschemas/TrackPointExtension/v1',
  'http://www.garmin.com/xmlschemas/TrackPointExtension/v2',
]);
const GARMIN_POWER_NAMESPACE = 'http://www.garmin.com/xmlschemas/PowerExtension/v1';
const CLUETRUST_NAMESPACE = 'http://www.cluetrust.com/XML/GPXDATA/1/0';

function escapeXml(value) {
  return String(value)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&apos;');
}

function formatIsoSeconds(timestamp) {
  const date = new Date(timestamp * 1000);
  return date.toISOString().replace('.000Z', 'Z');
}

export class DeltaCodec {
  parseGpx(gpxXml) {
    if (typeof DOMParser === 'undefined') {
      throw new InvalidFormatError('DOMParser is not available in this runtime.');
    }

    const parser = new DOMParser();
    const doc = parser.parseFromString(gpxXml, 'application/xml');
    const parseError = doc.getElementsByTagName('parsererror')[0];

    if (parseError || !doc.documentElement) {
      throw new InvalidFormatError('Failed to parse GPX XML.');
    }

    const root = doc.documentElement;
    if ((root.localName || '') !== 'gpx') {
      throw new InvalidFormatError('Root XML element must be <gpx>.');
    }

    const creator = root.getAttribute('creator') || '';
    let name = '';
    let type = '';

    const allElements = doc.getElementsByTagName('*');
    for (let i = 0; i < allElements.length; i++) {
      const el = allElements[i];
      if ((el.localName || '') === 'trk') {
        for (let j = 0; j < el.childNodes.length; j++) {
          const child = el.childNodes[j];
          if (child.nodeType !== 1) {
            continue;
          }
          if (name === '' && child.localName === 'name') {
            name = (child.textContent || '').trim();
          } else if (type === '' && child.localName === 'type') {
            type = (child.textContent || '').trim();
          }
        }
        break;
      }
    }

    const points = [];
    for (let i = 0; i < allElements.length; i++) {
      const el = allElements[i];
      const localName = el.localName || '';
      if (localName !== 'trkpt' && localName !== 'rtept') {
        continue;
      }

      if (!el.hasAttribute('lat') || !el.hasAttribute('lon')) {
        continue;
      }

      const point = {
        lat: Number.parseFloat(el.getAttribute('lat')),
        lon: Number.parseFloat(el.getAttribute('lon')),
        ele: null,
        time: null,
        hr: null,
        cad: null,
        power: null,
        atemp: null,
      };

      for (let j = 0; j < el.childNodes.length; j++) {
        const child = el.childNodes[j];
        if (child.nodeType !== 1) {
          continue;
        }
        const text = (child.textContent || '').trim();
        if (child.localName === 'ele' && text !== '') {
          point.ele = Number.parseFloat(text);
        } else if (child.localName === 'time' && text !== '') {
          const ms = Date.parse(text);
          point.time = Number.isNaN(ms) ? null : Math.trunc(ms / 1000);
        } else if (child.localName === 'extensions') {
          this.extractSensors(child, point);
        }
      }

      points.push(point);
    }

    return { creator, name, type, points };
  }

  encodeTrack(track, includeSensors = false) {
    const points = track.points || [];
    let hasEle = false;
    let hasTime = false;
    let hasSensors = false;

    for (const point of points) {
      if (point.ele !== null) {
        hasEle = true;
      }
      if (point.time !== null) {
        hasTime = true;
      }
      if (
        includeSensors &&
        (point.hr !== null || point.cad !== null || point.power !== null || point.atemp !== null)
      ) {
        hasSensors = true;
      }
    }

    let flags = FLAG_DELTA;
    if (hasEle) {
      flags |= FLAG_ELE;
    }
    if (hasTime) {
      flags |= FLAG_TIME;
    }
    if (hasSensors) {
      flags |= FLAG_SENSORS;
    }

    const out = [];
    encodeString(track.creator || '', out);
    encodeString(track.name || '', out);
    encodeString(track.type || '', out);
    encodeUnsigned(points.length, out);

    const lats = [];
    const lons = [];
    const eles = [];
    const times = [];
    const hrs = [];
    const cads = [];
    const powers = [];
    const atemps = [];

    for (const point of points) {
      lats.push(BigInt(Math.round(Number(point.lat) * LAT_LON_SCALE)));
      lons.push(BigInt(Math.round(Number(point.lon) * LAT_LON_SCALE)));
      eles.push(point.ele !== null ? BigInt(Math.round(Number(point.ele) * ELE_SCALE)) : null);
      times.push(point.time !== null ? BigInt(Math.trunc(Number(point.time))) : null);
      hrs.push(point.hr !== null ? BigInt(Math.trunc(Number(point.hr))) : null);
      cads.push(point.cad !== null ? BigInt(Math.trunc(Number(point.cad))) : null);
      powers.push(point.power !== null ? BigInt(Math.trunc(Number(point.power))) : null);
      atemps.push(
        point.atemp !== null ? BigInt(Math.round(Number(point.atemp) * TEMP_SCALE)) : null
      );
    }

    this.encodeRequiredColumn(lats, out);
    this.encodeRequiredColumn(lons, out);

    if (hasEle) {
      this.encodeOptionalColumn(eles, out);
    }
    if (hasTime) {
      this.encodeOptionalColumn(times, out);
    }
    if (hasSensors) {
      this.encodeOptionalColumn(hrs, out);
      this.encodeOptionalColumn(cads, out);
      this.encodeOptionalColumn(powers, out);
      this.encodeOptionalColumn(atemps, out);
    }

    return { payload: new Uint8Array(out), flags };
  }

  decodeTrack(payload, flags) {
    if ((flags & FLAG_DELTA) === 0) {
      throw new InvalidFormatError('Missing delta flag in GPXM 2.0 header.');
    }

    const state = { offset: 0 };
    const creator = decodeString(payload, state);
    const name = decodeString(payload, state);
    const type = decodeString(payload, state);
    const count = Number(decodeUnsigned(payload, state));

    const lats = this.decodeRequiredColumn(payload, state, count);
    const lons = this.decodeRequiredColumn(payload, state, count);

    const hasEle = (flags & FLAG_ELE) !== 0;
    const hasTime = (flags & FLAG_TIME) !== 0;
    const hasSensors = (flags & FLAG_SENSORS) !== 0;

    const eles = hasEle
      ? this.decodeOptionalColumn(payload, state, count)
      : new Array(count).fill(null);
    const times = hasTime
      ? this.decodeOptionalColumn(payload, state, count)
      : new Array(count).fill(null);
    const hrs = hasSensors
      ? this.decodeOptionalColumn(payload, state, count)
      : new Array(count).fill(null);
    const cads = hasSensors
      ? this.decodeOptionalColumn(payload, state, count)
      : new Array(count).fill(null);
    const powers = hasSensors
      ? this.decodeOptionalColumn(payload, state, count)
      : new Array(count).fill(null);
    const atemps = hasSensors
      ? this.decodeOptionalColumn(payload, state, count)
      : new Array(count).fill(null);

    if (state.offset !== payload.byteLength) {
      throw new InvalidFormatError('Trailing bytes found in GPXM 2.0 delta payload.');
    }

    const points = new Array(count);
    for (let i = 0; i < count; i++) {
      points[i] = {
        lat: Number(lats[i]) / LAT_LON_SCALE,
        lon: Number(lons[i]) / LAT_LON_SCALE,
        ele: eles[i] !== null ? Number(eles[i]) / ELE_SCALE : null,
        time: times[i] !== null ? Number(times[i]) : null,
        hr: hrs[i] !== null ? Number(hrs[i]) : null,
        cad: cads[i] !== null ? Number(cads[i]) : null,
        power: powers[i] !== null ? Number(powers[i]) : null,
        atemp: atemps[i] !== null ? Number(atemps[i]) / TEMP_SCALE : null,
      };
    }

    return { creator, name, type, points };
  }

  buildGpxXml(track) {
    const creator = escapeXml(track.creator || 'GPXM 2.0');
    const name = track.name || '';
    const type = track.type || '';
    const points = track.points || [];

    let hasTpx = false;
    let hasPower = false;
    for (const point of points) {
      if (point.hr !== null || point.cad !== null || point.atemp !== null) {
        hasTpx = true;
      }
      if (point.power !== null) {
        hasPower = true;
      }
    }

    const lines = [];
    lines.push('<?xml version="1.0" encoding="UTF-8"?>');

    let rootTag = `<gpx version="1.1" creator="${creator}" xmlns="http://www.topografix.com/GPX/1/1"`;
    if (hasTpx) {
      rootTag += ' xmlns:gpxtpx="http://www.garmin.com/xmlschemas/TrackPointExtension/v1"';
    }
    if (hasPower) {
      rootTag += ' xmlns:pwr="http://www.garmin.com/xmlschemas/PowerExtension/v1"';
    }
    rootTag += '>';
    lines.push(rootTag);
    lines.push('  <trk>');

    if (name !== '') {
      lines.push(`    <name>${escapeXml(name)}</name>`);
    }
    if (type !== '') {
      lines.push(`    <type>${escapeXml(type)}</type>`);
    }

    lines.push('    <trkseg>');
    for (const point of points) {
      const lat = Number(point.lat).toFixed(7);
      const lon = Number(point.lon).toFixed(7);
      lines.push(`      <trkpt lat="${lat}" lon="${lon}">`);

      if (point.ele !== null) {
        lines.push(`        <ele>${Number(point.ele).toFixed(1)}</ele>`);
      }
      if (point.time !== null) {
        lines.push(`        <time>${formatIsoSeconds(point.time)}</time>`);
      }

      const pointHasTpx = point.hr !== null || point.cad !== null || point.atemp !== null;
      if (pointHasTpx || point.power !== null) {
        lines.push('        <extensions>');
        if (pointHasTpx) {
          lines.push('          <gpxtpx:TrackPointExtension>');
          if (point.atemp !== null) {
            lines.push(`            <gpxtpx:atemp>${Number(point.atemp).toFixed(1)}</gpxtpx:atemp>`);
          }
          if (point.hr !== null) {
            lines.push(`            <gpxtpx:hr>${Math.trunc(point.hr)}</gpxtpx:hr>`);
          }
          if (point.cad !== null) {
            lines.push(`            <gpxtpx:cad>${Math.trunc(point.cad)}</gpxtpx:cad>`);
          }
          lines.push('          </gpxtpx:TrackPointExtension>');
        }
        if (point.power !== null) {
          lines.push(`          <pwr:PowerInWatts>${Math.trunc(point.power)}</pwr:PowerInWatts>`);
        }
        lines.push('        </extensions>');
      }

      lines.push('      </trkpt>');
    }
    lines.push('    </trkseg>');
    lines.push('  </trk>');
    lines.push('</gpx>');

    return `${lines.join('\n')}\n`;
  }

  extractSensors(node, point) {
    for (let i = 0; i < node.childNodes.length; i++) {
      const child = node.childNodes[i];
      if (child.nodeType !== 1) {
        continue;
      }

      const ns = child.namespaceURI || '';
      const name = child.localName || '';
      const text = (child.textContent || '').trim();

      if (TRACK_POINT_EXT_NAMESPACES.has(ns)) {
        if (name === 'hr' && text !== '') {
          point.hr = Number.parseInt(text, 10);
        } else if (name === 'cad' && text !== '') {
          point.cad = Number.parseInt(text, 10);
        } else if (name === 'atemp' && text !== '') {
          point.atemp = Number.parseFloat(text);
        }
      } else if (ns === GARMIN_POWER_NAMESPACE && name === 'PowerInWatts' && text !== '') {
        point.power = Number.parseInt(text, 10);
      } else if (ns === CLUETRUST_NAMESPACE) {
        if (name === 'hr' && text !== '') {
          point.hr = Number.parseInt(text, 10);
        } else if (name === 'cadence' && text !== '') {
          point.cad = Number.parseInt(text, 10);
        } else if (name === 'temp' && text !== '') {
          point.atemp = Number.parseFloat(text);
        }
      } else if (name === 'power' && text !== '') {
        point.power = Number.parseInt(text, 10);
      }

      if (child.childNodes.length > 0) {
        this.extractSensors(child, point);
      }
    }
  }

  encodeRequiredColumn(values, target) {
    let prev = 0n;
    for (const value of values) {
      encodeSigned(value - prev, target);
      prev = value;
    }
  }

  decodeRequiredColumn(data, state, count) {
    const values = new Array(count);
    let prev = 0n;
    for (let i = 0; i < count; i++) {
      const current = prev + decodeSigned(data, state);
      values[i] = current;
      prev = current;
    }
    return values;
  }

  encodeOptionalColumn(values, target) {
    const bitmapLength = Math.floor((values.length + 7) / 8);
    const bitmap = new Uint8Array(bitmapLength);

    for (let i = 0; i < values.length; i++) {
      if (values[i] !== null) {
        bitmap[i >> 3] |= 1 << (i & 7);
      }
    }

    for (let i = 0; i < bitmapLength; i++) {
      target.push(bitmap[i]);
    }

    let prev = 0n;
    for (const value of values) {
      if (value === null) {
        continue;
      }
      encodeSigned(value - prev, target);
      prev = value;
    }
  }

  decodeOptionalColumn(data, state, count) {
    const bitmapLength = Math.floor((count + 7) / 8);
    if (state.offset + bitmapLength > data.byteLength) {
      throw new InvalidFormatError('Unexpected end of column bitmap.');
    }

    const bitmap = data.subarray(state.offset, state.offset + bitmapLength);
    state.offset += bitmapLength;

    const values = new Array(count);
    let prev = 0n;
    for (let i = 0; i < count; i++) {
      const present = (bitmap[i >> 3] & (1 << (i & 7))) !== 0;
      if (!present) {
        values[i] = null;
        continue;
      }
      const current = prev + decodeSigned(data, state);
      values[i] = current;
      prev = current;
    }

    return values;
  }
}