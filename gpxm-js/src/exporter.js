function formatIsoSeconds(timestamp) {
  const date = new Date(timestamp * 1000);
  return date.toISOString().replace('.000Z', 'Z');
}

function encodePolylineValue(value) {
  let v = value < 0 ? ~(value << 1) : value << 1;
  let out = '';

  while (v >= 0x20) {
    out += String.fromCharCode((0x20 | (v & 0x1f)) + 63);
    v >>= 5;
  }

  return out + String.fromCharCode(v + 63);
}

export class Exporter {
  toGeoJson(track) {
    const points = track.points || [];
    const coordinates = points.map((point) => {
      const coord = [Number(point.lon), Number(point.lat)];
      if (point.ele !== null) {
        coord.push(Number(point.ele));
      }
      return coord;
    });

    return JSON.stringify({
      type: 'FeatureCollection',
      features: [
        {
          type: 'Feature',
          properties: {
            name: track.name || '',
            type: track.type || '',
            creator: track.creator || '',
            points: points.length,
          },
          geometry: {
            type: 'LineString',
            coordinates,
          },
        },
      ],
    });
  }

  toPolyline(track) {
    const points = track.points || [];
    let encoded = '';
    let prevLat = 0;
    let prevLon = 0;

    for (const point of points) {
      const lat = Math.round(Number(point.lat) * 100000);
      const lon = Math.round(Number(point.lon) * 100000);

      encoded += encodePolylineValue(lat - prevLat);
      encoded += encodePolylineValue(lon - prevLon);

      prevLat = lat;
      prevLon = lon;
    }

    return encoded;
  }

  toCsv(track) {
    const lines = ['lat,lon,ele,time,hr,cad,power,atemp'];
    for (const point of track.points || []) {
      lines.push(
        [
          Number(point.lat).toFixed(7),
          Number(point.lon).toFixed(7),
          point.ele !== null ? Number(point.ele).toFixed(1) : '',
          point.time !== null ? formatIsoSeconds(point.time) : '',
          point.hr !== null ? String(Math.trunc(point.hr)) : '',
          point.cad !== null ? String(Math.trunc(point.cad)) : '',
          point.power !== null ? String(Math.trunc(point.power)) : '',
          point.atemp !== null ? Number(point.atemp).toFixed(1) : '',
        ].join(',')
      );
    }

    return `${lines.join('\n')}\n`;
  }
}