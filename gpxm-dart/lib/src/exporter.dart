import 'dart:convert';

import 'delta_codec.dart';

class GpxmExporter {
  String toGeoJson(GpxmTrack track) {
    final coordinates = track.points.map((point) {
      final coord = <double>[point.lon, point.lat];
      if (point.ele != null) {
        coord.add(point.ele!);
      }
      return coord;
    }).toList();

    final collection = {
      'type': 'FeatureCollection',
      'features': [
        {
          'type': 'Feature',
          'properties': {
            'name': track.name,
            'type': track.type,
            'creator': track.creator,
            'points': track.points.length,
          },
          'geometry': {
            'type': 'LineString',
            'coordinates': coordinates,
          },
        },
      ],
    };

    return jsonEncode(collection);
  }

  String toPolyline(GpxmTrack track) {
    final buf = StringBuffer();
    var prevLat = 0;
    var prevLon = 0;

    for (final point in track.points) {
      final lat = (point.lat * 100000).round();
      final lon = (point.lon * 100000).round();

      buf.write(_encodePolylineValue(lat - prevLat));
      buf.write(_encodePolylineValue(lon - prevLon));

      prevLat = lat;
      prevLon = lon;
    }

    return buf.toString();
  }

  String toCsv(GpxmTrack track) {
    final lines = <String>['lat,lon,ele,time,hr,cad,power,atemp'];
    for (final point in track.points) {
      lines.add([
        point.lat.toStringAsFixed(7),
        point.lon.toStringAsFixed(7),
        point.ele != null ? point.ele!.toStringAsFixed(1) : '',
        point.time != null ? _formatIsoSeconds(point.time!) : '',
        point.hr != null ? point.hr.toString() : '',
        point.cad != null ? point.cad.toString() : '',
        point.power != null ? point.power.toString() : '',
        point.atemp != null ? point.atemp!.toStringAsFixed(1) : '',
      ].join(','));
    }

    return '${lines.join('\n')}\n';
  }

  String _encodePolylineValue(int value) {
    var v = value < 0 ? ~(value << 1) : (value << 1);
    final buf = StringBuffer();

    while (v >= 0x20) {
      buf.writeCharCode((0x20 | (v & 0x1F)) + 63);
      v = v >> 5;
    }

    buf.writeCharCode(v + 63);
    return buf.toString();
  }

  String _formatIsoSeconds(int timestamp) {
    final dt = DateTime.fromMillisecondsSinceEpoch(timestamp * 1000, isUtc: true);
    final y = dt.year.toString().padLeft(4, '0');
    final m = dt.month.toString().padLeft(2, '0');
    final d = dt.day.toString().padLeft(2, '0');
    final h = dt.hour.toString().padLeft(2, '0');
    final min = dt.minute.toString().padLeft(2, '0');
    final s = dt.second.toString().padLeft(2, '0');
    return '$y-$m-${d}T$h:$min:${s}Z';
  }
}