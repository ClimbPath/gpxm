from __future__ import annotations

from datetime import datetime, timezone
from xml.dom import minidom
from xml.sax.saxutils import escape, quoteattr

from .exceptions import InvalidFormatError
from .header import FLAG_DELTA, FLAG_ELE, FLAG_SENSORS, FLAG_TIME
from .options import Options
from .varint import read_svarint, read_uvarint, write_svarint, write_uvarint

COORD_SCALE = 10_000_000
ELE_SCALE = 100


def _local_name(node: minidom.Element) -> str:
    return node.localName or node.tagName.split(":")[-1]


def _has_any(values: list) -> bool:
    return any(v is not None for v in values)


def _write_string(buf: bytearray, text: str) -> None:
    raw = text.encode("utf-8")
    write_uvarint(buf, len(raw))
    buf.extend(raw)


def _read_string(data: bytes, offset: int) -> tuple[str, int]:
    length, offset = read_uvarint(data, offset)
    if offset + length > len(data):
        raise InvalidFormatError("Unexpected end of payload reading string.")
    try:
        text = data[offset : offset + length].decode("utf-8")
    except UnicodeDecodeError as exc:
        raise InvalidFormatError("Invalid UTF-8 string in GPXM payload.") from exc
    return text, offset + length


def _write_delta_column(buf: bytearray, values: list[float], scale: int) -> None:
    prev = 0
    for v in values:
        scaled = int(round(float(v) * scale))
        write_svarint(buf, scaled - prev)
        prev = scaled


def _read_delta_column(data: bytes, offset: int, count: int, scale: int) -> tuple[list[float | int], int]:
    out: list[float | int] = []
    prev = 0
    for _ in range(count):
        delta, offset = read_svarint(data, offset)
        val = prev + delta
        prev = val
        out.append(val if scale == 1 else val / scale)
    return out, offset


def _write_optional_delta_column(buf: bytearray, values: list, count: int, scale: int) -> None:
    bitmap_len = (count + 7) // 8
    bitmap = bytearray(bitmap_len)
    deltas = bytearray()
    prev = 0

    for i in range(count):
        v = values[i] if i < len(values) else None
        if v is None:
            continue
        bitmap[i >> 3] |= 1 << (i & 7)
        scaled = int(round(float(v) * scale))
        write_svarint(deltas, scaled - prev)
        prev = scaled

    buf.extend(bitmap)
    buf.extend(deltas)


def _read_optional_delta_column(
    data: bytes, offset: int, count: int, scale: int
) -> tuple[list[float | int | None], int]:
    bitmap_len = (count + 7) // 8
    if offset + bitmap_len > len(data):
        raise InvalidFormatError("Unexpected end of payload reading presence bitmap.")
    bitmap = data[offset : offset + bitmap_len]
    offset += bitmap_len

    out: list[float | int | None] = []
    prev = 0
    for i in range(count):
        if (bitmap[i >> 3] & (1 << (i & 7))) == 0:
            out.append(None)
            continue
        delta, offset = read_svarint(data, offset)
        val = prev + delta
        prev = val
        out.append(val if scale == 1 else val / scale)
    return out, offset


def _parse_iso_time(raw: str) -> int | None:
    text = raw.strip()
    if not text:
        return None
    if text.endswith("Z"):
        text = text[:-1] + "+00:00"
    try:
        dt = datetime.fromisoformat(text)
    except ValueError:
        return None
    if dt.tzinfo is None:
        dt = dt.replace(tzinfo=timezone.utc)
    return int(dt.timestamp())


def _extract_sensors(el: minidom.Element, sensors: dict[str, int | None]) -> None:
    for child in el.childNodes:
        if child.nodeType != minidom.Node.ELEMENT_NODE:
            continue
        name = _local_name(child).lower()
        text = "".join(
            n.data for n in child.childNodes if n.nodeType == minidom.Node.TEXT_NODE
        ).strip()
        if name == "hr" and text:
            try:
                sensors["hr"] = int(round(float(text)))
            except ValueError:
                pass
        elif name in ("cad", "cadence") and text:
            try:
                sensors["cad"] = int(round(float(text)))
            except ValueError:
                pass
        elif name in ("power", "powerinwatts") and text:
            try:
                sensors["power"] = int(round(float(text)))
            except ValueError:
                pass
        elif name in ("atemp", "temp") and text:
            try:
                sensors["atemp"] = int(round(float(text)))
            except ValueError:
                pass
        elif child.childNodes:
            _extract_sensors(child, sensors)


class DeltaCodec:
    def parse_gpx(self, xml_data: str | bytes) -> dict:
        text = xml_data.decode("utf-8") if isinstance(xml_data, (bytes, bytearray)) else xml_data
        try:
            doc = minidom.parseString(text)
        except Exception as exc:
            raise InvalidFormatError("Failed to parse GPX XML.") from exc

        root = doc.documentElement
        if root is None or _local_name(root).lower() != "gpx":
            raise InvalidFormatError("Root XML element must be <gpx>.")

        creator = root.getAttribute("creator") or ""
        name = ""
        track_type = ""

        trks = [n for n in root.childNodes if n.nodeType == minidom.Node.ELEMENT_NODE and _local_name(n) == "trk"]
        if trks:
            for child in trks[0].childNodes:
                if child.nodeType != minidom.Node.ELEMENT_NODE:
                    continue
                lname = _local_name(child)
                val = "".join(
                    n.data for n in child.childNodes if n.nodeType == minidom.Node.TEXT_NODE
                ).strip()
                if lname == "name" and not name:
                    name = val
                elif lname == "type" and not track_type:
                    track_type = val

        points: list[dict] = []
        for trkpt in doc.getElementsByTagName("*"):
            if _local_name(trkpt) != "trkpt":
                continue
            lat_raw = trkpt.getAttribute("lat")
            lon_raw = trkpt.getAttribute("lon")
            if not lat_raw or not lon_raw:
                continue
            try:
                lat = float(lat_raw)
                lon = float(lon_raw)
            except ValueError as exc:
                raise InvalidFormatError("Invalid trkpt coordinate.") from exc

            ele: float | None = None
            ts: int | None = None
            sensors: dict[str, int | None] = {
                "hr": None,
                "cad": None,
                "power": None,
                "atemp": None,
            }

            for child in trkpt.childNodes:
                if child.nodeType != minidom.Node.ELEMENT_NODE:
                    continue
                lname = _local_name(child)
                if lname == "ele":
                    raw = "".join(
                        n.data for n in child.childNodes if n.nodeType == minidom.Node.TEXT_NODE
                    ).strip()
                    if raw:
                        try:
                            ele = float(raw)
                        except ValueError:
                            pass
                elif lname == "time":
                    raw = "".join(
                        n.data for n in child.childNodes if n.nodeType == minidom.Node.TEXT_NODE
                    ).strip()
                    if raw:
                        ts = _parse_iso_time(raw)
                elif lname == "extensions":
                    _extract_sensors(child, sensors)

            points.append(
                {
                    "lat": lat,
                    "lon": lon,
                    "ele": ele,
                    "time": ts,
                    "hr": sensors["hr"],
                    "cad": sensors["cad"],
                    "power": sensors["power"],
                    "atemp": sensors["atemp"],
                }
            )

        return {
            "creator": creator,
            "name": name,
            "type": track_type,
            "points": points,
        }

    def encode_track(self, track: dict, options: bool | Options = False) -> tuple[bytes, int]:
        opts = (
            options
            if isinstance(options, Options)
            else Options(include_ele=True, include_time=True, include_sensors=bool(options))
        )

        points = track.get("points", [])
        count = len(points)

        lats = [p["lat"] for p in points]
        lons = [p["lon"] for p in points]
        eles = [p.get("ele") for p in points]
        times = [p.get("time") for p in points]
        hrs = [p.get("hr") for p in points]
        cads = [p.get("cad") for p in points]
        powers = [p.get("power") for p in points]
        atemps = [p.get("atemp") for p in points]

        has_ele = opts.include_ele and _has_any(eles)
        has_time = opts.include_time and _has_any(times)

        keep_hr = opts.include_sensors and not opts.strip_extensions and not opts.remove_heart_rate
        keep_cad = opts.include_sensors and not opts.strip_extensions and not opts.remove_cadence
        keep_power = opts.include_sensors and not opts.strip_extensions and not opts.remove_power
        keep_atemp = opts.include_sensors and not opts.strip_extensions and not opts.remove_temperature

        has_hr = keep_hr and _has_any(hrs)
        has_cad = keep_cad and _has_any(cads)
        has_power = keep_power and _has_any(powers)
        has_atemp = keep_atemp and _has_any(atemps)
        has_sensors = has_hr or has_cad or has_power or has_atemp

        flags = FLAG_DELTA
        if has_ele:
            flags |= FLAG_ELE
        if has_time:
            flags |= FLAG_TIME
        if has_sensors:
            flags |= FLAG_SENSORS

        buf = bytearray()
        write_uvarint(buf, count)
        _write_string(buf, str(track.get("creator", "")))
        _write_string(buf, str(track.get("name", "")))
        _write_string(buf, str(track.get("type", "")))

        _write_delta_column(buf, lats, COORD_SCALE)
        _write_delta_column(buf, lons, COORD_SCALE)

        if has_ele:
            _write_optional_delta_column(buf, eles, count, ELE_SCALE)
        if has_time:
            _write_optional_delta_column(buf, times, count, 1)
        if has_sensors:
            _write_optional_delta_column(buf, hrs if has_hr else [], count, 1)
            _write_optional_delta_column(buf, cads if has_cad else [], count, 1)
            _write_optional_delta_column(buf, powers if has_power else [], count, 1)
            _write_optional_delta_column(buf, atemps if has_atemp else [], count, 1)

        return bytes(buf), flags

    def decode_track(self, payload: bytes, flags: int) -> dict:
        offset = 0
        count, offset = read_uvarint(payload, offset)
        creator, offset = _read_string(payload, offset)
        name, offset = _read_string(payload, offset)
        track_type, offset = _read_string(payload, offset)

        lats, offset = _read_delta_column(payload, offset, count, COORD_SCALE)
        lons, offset = _read_delta_column(payload, offset, count, COORD_SCALE)

        if flags & FLAG_ELE:
            eles, offset = _read_optional_delta_column(payload, offset, count, ELE_SCALE)
        else:
            eles = [None] * count

        if flags & FLAG_TIME:
            times, offset = _read_optional_delta_column(payload, offset, count, 1)
        else:
            times = [None] * count

        if flags & FLAG_SENSORS:
            hrs, offset = _read_optional_delta_column(payload, offset, count, 1)
            cads, offset = _read_optional_delta_column(payload, offset, count, 1)
            powers, offset = _read_optional_delta_column(payload, offset, count, 1)
            atemps, offset = _read_optional_delta_column(payload, offset, count, 1)
        else:
            hrs = [None] * count
            cads = [None] * count
            powers = [None] * count
            atemps = [None] * count

        if offset != len(payload):
            raise InvalidFormatError("Trailing bytes detected in GPXM v2 payload.")

        points = [
            {
                "lat": lats[i],
                "lon": lons[i],
                "ele": eles[i],
                "time": times[i],
                "hr": hrs[i],
                "cad": cads[i],
                "power": powers[i],
                "atemp": atemps[i],
            }
            for i in range(count)
        ]

        return {
            "creator": creator,
            "name": name,
            "type": track_type,
            "points": points,
        }

    def build_gpx_xml(self, track: dict) -> str:
        creator = quoteattr(str(track.get("creator") or "GPXM"))
        name = str(track.get("name") or "")
        track_type = str(track.get("type") or "")

        lines = [
            '<?xml version="1.0" encoding="UTF-8"?>',
            f'<gpx version="1.1" creator={creator} xmlns="http://www.topografix.com/GPX/1/1" xmlns:gpxtpx="http://www.garmin.com/xmlschemas/TrackPointExtension/v1">',
            "  <trk>",
        ]
        if name:
            lines.append(f"    <name>{escape(name)}</name>")
        if track_type:
            lines.append(f"    <type>{escape(track_type)}</type>")
        lines.append("    <trkseg>")

        for pt in track.get("points", []):
            lat = f"{float(pt['lat']):.7f}"
            lon = f"{float(pt['lon']):.7f}"
            ele = pt.get("ele")
            ts = pt.get("time")
            hr = pt.get("hr")
            cad = pt.get("cad")
            power = pt.get("power")
            atemp = pt.get("atemp")
            has_sensors = any(v is not None for v in (hr, cad, power, atemp))

            if ele is None and ts is None and not has_sensors:
                lines.append(f'      <trkpt lat="{lat}" lon="{lon}"/>')
                continue

            lines.append(f'      <trkpt lat="{lat}" lon="{lon}">')
            if ele is not None:
                ele_str = f"{float(ele):.2f}".rstrip("0").rstrip(".")
                lines.append(f"        <ele>{ele_str}</ele>")
            if ts is not None:
                iso = datetime.fromtimestamp(int(ts), tz=timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
                lines.append(f"        <time>{iso}</time>")
            if has_sensors:
                lines.append("        <extensions>")
                if power is not None:
                    lines.append(f"          <power>{int(power)}</power>")
                if any(v is not None for v in (hr, cad, atemp)):
                    lines.append("          <gpxtpx:TrackPointExtension>")
                    if hr is not None:
                        lines.append(f"            <gpxtpx:hr>{int(hr)}</gpxtpx:hr>")
                    if cad is not None:
                        lines.append(f"            <gpxtpx:cad>{int(cad)}</gpxtpx:cad>")
                    if atemp is not None:
                        lines.append(f"            <gpxtpx:atemp>{int(atemp)}</gpxtpx:atemp>")
                    lines.append("          </gpxtpx:TrackPointExtension>")
                lines.append("        </extensions>")
            lines.append("      </trkpt>")

        lines.extend(["    </trkseg>", "  </trk>", "</gpx>", ""])
        return "\n".join(lines)