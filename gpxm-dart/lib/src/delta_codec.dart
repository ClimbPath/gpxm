import 'dart:typed_data';

import 'exceptions.dart';
import 'header.dart';
import 'options.dart';
import 'varint.dart';

class GpxmPoint {
  final double lat;
  final double lon;
  double? ele;
  int? time;
  int? hr;
  int? cad;
  int? power;
  double? atemp;

  GpxmPoint({
    required this.lat,
    required this.lon,
    this.ele,
    this.time,
    this.hr,
    this.cad,
    this.power,
    this.atemp,
  });
}

class GpxmTrack {
  final String creator;
  final String name;
  final String type;
  final List<GpxmPoint> points;

  GpxmTrack({
    required this.creator,
    required this.name,
    required this.type,
    required this.points,
  });
}

class GpxmDeltaPayload {
  final Uint8List bytes;
  final int flags;

  GpxmDeltaPayload(this.bytes, this.flags);
}

class _XmlToken {
  final String name;
  final String localName;
  final String namespace;
  final Map<String, String> attributes;
  final bool selfClosing;

  _XmlToken({
    required this.name,
    required this.localName,
    required this.namespace,
    required this.attributes,
    required this.selfClosing,
  });
}

class GpxmDeltaCodec {
  static const int _latLonScale = 10000000;
  static const int _eleScale = 10;
  static const int _tempScale = 10;

  static const Set<String> _trackPointExtNamespaces = {
    'http://www.garmin.com/xmlschemas/TrackPointExtension/v1',
    'http://www.garmin.com/xmlschemas/TrackPointExtension/v2',
  };
  static const String _garminPowerNamespace =
      'http://www.garmin.com/xmlschemas/PowerExtension/v1';
  static const String _cluetrustNamespace =
      'http://www.cluetrust.com/XML/GPXDATA/1/0';

  GpxmTrack parseGpx(String xml) {
    final len = xml.length;
    var pos = 0;
    var rootSeen = false;

    String creator = '';
    String name = '';
    String type = '';
    final points = <GpxmPoint>[];

    final nsStack = <Map<String, String>>[{}];
    final tagStack = <String>[];
    final localStack = <String>[];
    final nsUriStack = <String>[];

    var inTrk = false;
    var inExtensions = false;
    GpxmPoint? currentPoint;
    final textBuffer = StringBuffer();

    while (pos < len) {
      final lt = xml.indexOf('<', pos);
      if (lt == -1) {
        if (pos < len) {
          textBuffer.write(xml.substring(pos));
        }
        break;
      }

      if (lt > pos) {
        textBuffer.write(xml.substring(pos, lt));
      }

      if (xml.startsWith('<!--', lt)) {
        final end = xml.indexOf('-->', lt + 4);
        if (end == -1) {
          throw InvalidFormatException('Unterminated XML comment.');
        }
        pos = end + 3;
        continue;
      }

      if (xml.startsWith('<?', lt)) {
        final end = xml.indexOf('?>', lt + 2);
        if (end == -1) {
          throw InvalidFormatException('Unterminated XML processing instruction.');
        }
        pos = end + 2;
        continue;
      }

      if (xml.startsWith('<![CDATA[', lt)) {
        final end = xml.indexOf(']]>', lt + 9);
        if (end == -1) {
          throw InvalidFormatException('Unterminated CDATA section.');
        }
        textBuffer.write(xml.substring(lt + 9, end));
        pos = end + 3;
        continue;
      }

      final gt = _findTagEnd(xml, lt + 1);
      if (gt == -1) {
        throw InvalidFormatException('Unterminated XML tag.');
      }

      final rawTag = xml.substring(lt + 1, gt).trim();
      pos = gt + 1;

      if (rawTag.isEmpty) {
        throw InvalidFormatException('Empty XML tag.');
      }

      if (rawTag.startsWith('!')) {
        continue;
      }

      if (rawTag.startsWith('/')) {
        final text = _unescapeXml(textBuffer.toString().trim());
        textBuffer.clear();

        if (localStack.isNotEmpty) {
          final closingLocal = localStack.removeLast();
          final closingNs = nsUriStack.removeLast();
          tagStack.removeLast();
          nsStack.removeLast();

          if (inTrk &&
              currentPoint == null &&
              tagStack.isNotEmpty &&
              localStack.last == 'trk') {
            if (name.isEmpty && closingLocal == 'name') {
              name = text;
            } else if (type.isEmpty && closingLocal == 'type') {
              type = text;
            }
          }

          if (currentPoint != null) {
            if (!inExtensions) {
              if (closingLocal == 'ele' && text.isNotEmpty) {
                currentPoint.ele = double.tryParse(text);
              } else if (closingLocal == 'time' && text.isNotEmpty) {
                final dt = DateTime.tryParse(text);
                currentPoint.time =
                    dt != null ? (dt.toUtc().millisecondsSinceEpoch ~/ 1000) : null;
              }
            } else {
              _applySensor(closingNs, closingLocal, text, currentPoint);
            }
          }

          if (closingLocal == 'extensions') {
            inExtensions = false;
          } else if (closingLocal == 'trkpt' || closingLocal == 'rtept') {
            if (currentPoint != null) {
              points.add(currentPoint);
              currentPoint = null;
            }
          } else if (closingLocal == 'trk') {
            inTrk = false;
          }
        }
        continue;
      }

      textBuffer.clear();
      final token = _parseStartTag(rawTag, nsStack.last);

      if (!rootSeen) {
        rootSeen = true;
        if (token.localName != 'gpx') {
          throw InvalidFormatException('Root XML element must be <gpx>.');
        }
        creator = token.attributes['creator'] ?? '';
      }

      final nextNs = Map<String, String>.from(nsStack.last);
      for (final entry in token.attributes.entries) {
        if (entry.key == 'xmlns') {
          nextNs[''] = entry.value;
        } else if (entry.key.startsWith('xmlns:')) {
          nextNs[entry.key.substring(6)] = entry.value;
        }
      }

      final resolvedToken = _resolveNamespace(token, nextNs);

      if (resolvedToken.localName == 'trk') {
        inTrk = true;
      } else if (resolvedToken.localName == 'trkpt' ||
          resolvedToken.localName == 'rtept') {
        final latStr = resolvedToken.attributes['lat'];
        final lonStr = resolvedToken.attributes['lon'];
        if (latStr != null && lonStr != null) {
          final lat = double.tryParse(latStr);
          final lon = double.tryParse(lonStr);
          if (lat != null && lon != null) {
            currentPoint = GpxmPoint(lat: lat, lon: lon);
          }
        }
      } else if (resolvedToken.localName == 'extensions' &&
          currentPoint != null) {
        inExtensions = true;
      }

      if (resolvedToken.selfClosing) {
        if (resolvedToken.localName == 'trkpt' ||
            resolvedToken.localName == 'rtept') {
          if (currentPoint != null) {
            points.add(currentPoint);
            currentPoint = null;
          }
        } else if (resolvedToken.localName == 'extensions') {
          inExtensions = false;
        } else if (resolvedToken.localName == 'trk') {
          inTrk = false;
        }
      } else {
        nsStack.add(nextNs);
        tagStack.add(resolvedToken.name);
        localStack.add(resolvedToken.localName);
        nsUriStack.add(resolvedToken.namespace);
      }
    }

    if (!rootSeen) {
      throw InvalidFormatException('Failed to parse GPX XML.');
    }

    return GpxmTrack(
      creator: creator,
      name: name,
      type: type,
      points: points,
    );
  }

  GpxmDeltaPayload encodeTrack(
    GpxmTrack track, {
    bool includeSensors = false,
    GpxmOptions? options,
  }) {
    final opts = options ??
        GpxmOptions(
          includeEle: true,
          includeTime: true,
          includeSensors: includeSensors,
        );

    final points = track.points;
    var hasEle = false;
    var hasTime = false;
    var hasHr = false;
    var hasCad = false;
    var hasPower = false;
    var hasAtemp = false;

    final keepHr =
        opts.includeSensors && !opts.stripExtensions && !opts.removeHeartRate;
    final keepCad =
        opts.includeSensors && !opts.stripExtensions && !opts.removeCadence;
    final keepPower =
        opts.includeSensors && !opts.stripExtensions && !opts.removePower;
    final keepAtemp =
        opts.includeSensors && !opts.stripExtensions && !opts.removeTemperature;

    for (final point in points) {
      if (opts.includeEle && point.ele != null) {
        hasEle = true;
      }
      if (opts.includeTime && point.time != null) {
        hasTime = true;
      }
      if (keepHr && point.hr != null) {
        hasHr = true;
      }
      if (keepCad && point.cad != null) {
        hasCad = true;
      }
      if (keepPower && point.power != null) {
        hasPower = true;
      }
      if (keepAtemp && point.atemp != null) {
        hasAtemp = true;
      }
    }

    final hasSensors = hasHr || hasCad || hasPower || hasAtemp;

    var flags = GpxmHeader.flagDelta;
    if (hasEle) {
      flags |= GpxmHeader.flagEle;
    }
    if (hasTime) {
      flags |= GpxmHeader.flagTime;
    }
    if (hasSensors) {
      flags |= GpxmHeader.flagSensors;
    }

    final builder = BytesBuilder(copy: false);
    GpxmVarint.encodeString(track.creator, builder);
    GpxmVarint.encodeString(track.name, builder);
    GpxmVarint.encodeString(track.type, builder);
    GpxmVarint.encodeUnsigned(points.length, builder);

    final lats = <int>[];
    final lons = <int>[];
    final eles = <int?>[];
    final times = <int?>[];
    final hrs = <int?>[];
    final cads = <int?>[];
    final powers = <int?>[];
    final atemps = <int?>[];

    for (final point in points) {
      lats.add((point.lat * _latLonScale).round());
      lons.add((point.lon * _latLonScale).round());
      eles.add(
        hasEle && point.ele != null ? (point.ele! * _eleScale).round() : null,
      );
      times.add(hasTime ? point.time : null);
      hrs.add(hasHr ? point.hr : null);
      cads.add(hasCad ? point.cad : null);
      powers.add(hasPower ? point.power : null);
      atemps.add(
        hasAtemp && point.atemp != null
            ? (point.atemp! * _tempScale).round()
            : null,
      );
    }

    _encodeRequiredColumn(lats, builder);
    _encodeRequiredColumn(lons, builder);

    if (hasEle) {
      _encodeOptionalColumn(eles, builder);
    }
    if (hasTime) {
      _encodeOptionalColumn(times, builder);
    }
    if (hasSensors) {
      _encodeOptionalColumn(hrs, builder);
      _encodeOptionalColumn(cads, builder);
      _encodeOptionalColumn(powers, builder);
      _encodeOptionalColumn(atemps, builder);
    }

    return GpxmDeltaPayload(builder.toBytes(), flags);
  }

  GpxmTrack decodeTrack(Uint8List payload, int flags) {
    if ((flags & GpxmHeader.flagDelta) == 0) {
      throw InvalidFormatException('Missing delta flag in GPXM 2.0 header.');
    }

    final offset = VarintOffset();
    final creator = GpxmVarint.decodeString(payload, offset);
    final name = GpxmVarint.decodeString(payload, offset);
    final type = GpxmVarint.decodeString(payload, offset);
    final count = GpxmVarint.decodeUnsigned(payload, offset);

    final lats = _decodeRequiredColumn(payload, offset, count);
    final lons = _decodeRequiredColumn(payload, offset, count);

    final hasEle = (flags & GpxmHeader.flagEle) != 0;
    final hasTime = (flags & GpxmHeader.flagTime) != 0;
    final hasSensors = (flags & GpxmHeader.flagSensors) != 0;

    final eles = hasEle
        ? _decodeOptionalColumn(payload, offset, count)
        : List<int?>.filled(count, null);
    final times = hasTime
        ? _decodeOptionalColumn(payload, offset, count)
        : List<int?>.filled(count, null);
    final hrs = hasSensors
        ? _decodeOptionalColumn(payload, offset, count)
        : List<int?>.filled(count, null);
    final cads = hasSensors
        ? _decodeOptionalColumn(payload, offset, count)
        : List<int?>.filled(count, null);
    final powers = hasSensors
        ? _decodeOptionalColumn(payload, offset, count)
        : List<int?>.filled(count, null);
    final atemps = hasSensors
        ? _decodeOptionalColumn(payload, offset, count)
        : List<int?>.filled(count, null);

    if (offset.value != payload.length) {
      throw InvalidFormatException(
        'Trailing bytes found in GPXM 2.0 delta payload.',
      );
    }

    final points = List<GpxmPoint>.generate(count, (i) {
      return GpxmPoint(
        lat: lats[i] / _latLonScale,
        lon: lons[i] / _latLonScale,
        ele: eles[i] != null ? eles[i]! / _eleScale : null,
        time: times[i],
        hr: hrs[i],
        cad: cads[i],
        power: powers[i],
        atemp: atemps[i] != null ? atemps[i]! / _tempScale : null,
      );
    });

    return GpxmTrack(
      creator: creator,
      name: name,
      type: type,
      points: points,
    );
  }

  String buildGpxXml(GpxmTrack track) {
    final creator = _escapeXml(
      track.creator.isNotEmpty ? track.creator : 'GPXM 2.0',
    );
    var hasTpx = false;
    var hasPower = false;

    for (final point in track.points) {
      if (point.hr != null || point.cad != null || point.atemp != null) {
        hasTpx = true;
      }
      if (point.power != null) {
        hasPower = true;
      }
    }

    final buf = StringBuffer();
    buf.writeln('<?xml version="1.0" encoding="UTF-8"?>');
    buf.write(
      '<gpx version="1.1" creator="$creator" xmlns="http://www.topografix.com/GPX/1/1"',
    );
    if (hasTpx) {
      buf.write(
        ' xmlns:gpxtpx="http://www.garmin.com/xmlschemas/TrackPointExtension/v1"',
      );
    }
    if (hasPower) {
      buf.write(
        ' xmlns:pwr="http://www.garmin.com/xmlschemas/PowerExtension/v1"',
      );
    }
    buf.writeln('>');
    buf.writeln('  <trk>');

    if (track.name.isNotEmpty) {
      buf.writeln('    <name>${_escapeXml(track.name)}</name>');
    }
    if (track.type.isNotEmpty) {
      buf.writeln('    <type>${_escapeXml(track.type)}</type>');
    }

    buf.writeln('    <trkseg>');
    for (final point in track.points) {
      final lat = point.lat.toStringAsFixed(7);
      final lon = point.lon.toStringAsFixed(7);
      buf.writeln('      <trkpt lat="$lat" lon="$lon">');

      if (point.ele != null) {
        buf.writeln('        <ele>${point.ele!.toStringAsFixed(1)}</ele>');
      }
      if (point.time != null) {
        buf.writeln('        <time>${_formatIsoSeconds(point.time!)}</time>');
      }

      final pointHasTpx =
          point.hr != null || point.cad != null || point.atemp != null;
      if (pointHasTpx || point.power != null) {
        buf.writeln('        <extensions>');
        if (pointHasTpx) {
          buf.writeln('          <gpxtpx:TrackPointExtension>');
          if (point.atemp != null) {
            buf.writeln(
              '            <gpxtpx:atemp>${point.atemp!.toStringAsFixed(1)}</gpxtpx:atemp>',
            );
          }
          if (point.hr != null) {
            buf.writeln('            <gpxtpx:hr>${point.hr}</gpxtpx:hr>');
          }
          if (point.cad != null) {
            buf.writeln('            <gpxtpx:cad>${point.cad}</gpxtpx:cad>');
          }
          buf.writeln('          </gpxtpx:TrackPointExtension>');
        }
        if (point.power != null) {
          buf.writeln(
            '          <pwr:PowerInWatts>${point.power}</pwr:PowerInWatts>',
          );
        }
        buf.writeln('        </extensions>');
      }

      buf.writeln('      </trkpt>');
    }
    buf.writeln('    </trkseg>');
    buf.writeln('  </trk>');
    buf.writeln('</gpx>');

    return buf.toString();
  }

  void _applySensor(String ns, String local, String text, GpxmPoint point) {
    if (text.isEmpty) {
      return;
    }

    if (_trackPointExtNamespaces.contains(ns)) {
      if (local == 'hr') {
        point.hr = int.tryParse(text);
      } else if (local == 'cad') {
        point.cad = int.tryParse(text);
      } else if (local == 'atemp') {
        point.atemp = double.tryParse(text);
      }
    } else if (ns == _garminPowerNamespace && local == 'PowerInWatts') {
      point.power = int.tryParse(text);
    } else if (ns == _cluetrustNamespace) {
      if (local == 'hr') {
        point.hr = int.tryParse(text);
      } else if (local == 'cadence') {
        point.cad = int.tryParse(text);
      } else if (local == 'temp') {
        point.atemp = double.tryParse(text);
      }
    } else if (local == 'power') {
      point.power = int.tryParse(text);
    }
  }

  void _encodeRequiredColumn(List<int> values, BytesBuilder target) {
    var prev = 0;
    for (final value in values) {
      GpxmVarint.encodeSigned(value - prev, target);
      prev = value;
    }
  }

  List<int> _decodeRequiredColumn(
    Uint8List data,
    VarintOffset offset,
    int count,
  ) {
    final values = List<int>.filled(count, 0);
    var prev = 0;
    for (var i = 0; i < count; i++) {
      final current = prev + GpxmVarint.decodeSigned(data, offset);
      values[i] = current;
      prev = current;
    }
    return values;
  }

  void _encodeOptionalColumn(List<int?> values, BytesBuilder target) {
    final bitmapLength = (values.length + 7) ~/ 8;
    final bitmap = Uint8List(bitmapLength);

    for (var i = 0; i < values.length; i++) {
      if (values[i] != null) {
        bitmap[i >> 3] |= 1 << (i & 7);
      }
    }

    target.add(bitmap);

    var prev = 0;
    for (final value in values) {
      if (value == null) {
        continue;
      }
      GpxmVarint.encodeSigned(value - prev, target);
      prev = value;
    }
  }

  List<int?> _decodeOptionalColumn(
    Uint8List data,
    VarintOffset offset,
    int count,
  ) {
    final bitmapLength = (count + 7) ~/ 8;
    if (offset.value + bitmapLength > data.length) {
      throw InvalidFormatException('Unexpected end of column bitmap.');
    }

    final bitmap = data.sublist(offset.value, offset.value + bitmapLength);
    offset.value += bitmapLength;

    final values = List<int?>.filled(count, null);
    var prev = 0;
    for (var i = 0; i < count; i++) {
      final present = (bitmap[i >> 3] & (1 << (i & 7))) != 0;
      if (!present) {
        continue;
      }
      final current = prev + GpxmVarint.decodeSigned(data, offset);
      values[i] = current;
      prev = current;
    }

    return values;
  }

  int _findTagEnd(String xml, int start) {
    var quote = '';
    for (var i = start; i < xml.length; i++) {
      final ch = xml[i];
      if (quote.isNotEmpty) {
        if (ch == quote) {
          quote = '';
        }
      } else if (ch == '"' || ch == "'") {
        quote = ch;
      } else if (ch == '>') {
        return i;
      }
    }
    return -1;
  }

  _XmlToken _parseStartTag(String raw, Map<String, String> parentNs) {
    var content = raw.trim();
    var selfClosing = false;
    if (content.endsWith('/')) {
      selfClosing = true;
      content = content.substring(0, content.length - 1).trim();
    }

    final nameEnd = content.indexOf(RegExp(r'\s'));
    final tagName = nameEnd == -1 ? content : content.substring(0, nameEnd);
    final attrs = <String, String>{};

    if (nameEnd != -1) {
      final attrStr = content.substring(nameEnd);
      final pattern = RegExp(r'([^\s=/>]+)\s*=\s*(?:"([^"]*)"|' "'" r"([^']*))");
      for (final match in pattern.allMatches(attrStr)) {
        final key = match.group(1)!;
        final val = _unescapeXml(match.group(2) ?? match.group(3) ?? '');
        attrs[key] = val;
      }
    }

    final colon = tagName.indexOf(':');
    final localName = colon == -1 ? tagName : tagName.substring(colon + 1);

    return _XmlToken(
      name: tagName,
      localName: localName,
      namespace: parentNs[''] ?? '',
      attributes: attrs,
      selfClosing: selfClosing,
    );
  }

  _XmlToken _resolveNamespace(_XmlToken token, Map<String, String> nsMap) {
    final colon = token.name.indexOf(':');
    final prefix = colon == -1 ? '' : token.name.substring(0, colon);
    return _XmlToken(
      name: token.name,
      localName: token.localName,
      namespace: nsMap[prefix] ?? '',
      attributes: token.attributes,
      selfClosing: token.selfClosing,
    );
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

  String _escapeXml(String value) {
    return value
        .replaceAll('&', '&amp;')
        .replaceAll('<', '&lt;')
        .replaceAll('>', '&gt;')
        .replaceAll('"', '&quot;')
        .replaceAll("'", '&apos;');
  }

  String _unescapeXml(String value) {
    return value
        .replaceAll('&lt;', '<')
        .replaceAll('&gt;', '>')
        .replaceAll('&quot;', '"')
        .replaceAll('&apos;', "'")
        .replaceAll('&amp;', '&');
  }
}