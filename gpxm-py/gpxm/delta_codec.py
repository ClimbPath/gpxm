from __future__ import annotations

from datetime import datetime, timezone
from typing import Any
from xml.dom import minidom
from xml.sax.saxutils import escape, quoteattr

from .exceptions import InvalidFormatError
from .header import FLAG_DELTA, FLAG_ELE, FLAG_SENSORS, FLAG_TIME
from .varint import (
    decode_signed,
    decode_string,
    decode_unsigned,
    encode_signed,
    encode_string,
    encode_unsigned,
)

LAT_LON_SCALE = 10000000
ELE_SCALE = 10
TEMP_SCALE = 10

TRACK_POINT_EXT_NAMESPACES = frozenset(
    {
        "http://www.garmin.com/xmlschemas/TrackPointExtension/v1",
        "http://www.garmin.com/xmlschemas/TrackPointExtension/v2",
    }
)
GARMIN_POWER_NAMESPACE = "http://www.garmin.com/xmlschemas/PowerExtension/v1"
CLUETRUST_NAMESPACE = "http://www.cluetrust.com/XML/GPXDATA/1/0"


def _element_text(node: minidom.Element) -> str:
    parts: list[str] = []
    for child in node.childNodes:
        if child.nodeType in (child.TEXT_NODE, child.CDATA_SECTION_NODE):
            parts.append(child.data)
    return "".join(parts).strip()


def _parse_iso_timestamp(text: str) -> int | None:
    try:
        normalized = text.replace("Z", "+00:00")
        dt = datetime.fromisoformat(normalized)
        if dt.tzinfo is None:
            dt = dt.replace(tzinfo=timezone.utc)
        return int(dt.timestamp())
    except ValueError:
        return None


def _format_iso_seconds(timestamp: int) -> str:
    return datetime.fromtimestamp(timestamp, tz=timezone.utc).strftime(
        "%Y-%m-%dT%H:%M:%SZ"
    )


class DeltaCodec:
    def parse_gpx(self, gpx_xml: str | bytes) -> dict[str, Any]:
        if isinstance(gpx_xml, (bytes, bytearray)):
            try:
                xml_text = gpx_xml.decode("utf-8")
            except UnicodeDecodeError as exc:
                raise InvalidFormatError("Input GPX is not valid UTF-8.") from exc
        else:
            xml_text = gpx_xml

        try:
            doc = minidom.parseString(xml_text)
        except Exception as exc:
            raise InvalidFormatError("Failed to parse GPX XML.") from exc

        root = doc.documentElement
        if root is None or (root.localName or root.tagName) != "gpx":
            raise InvalidFormatError("Root XML element must be <gpx>.")

        creator = root.getAttribute("creator") or ""
        name = ""
        track_type = ""

        for el in doc.getElementsByTagName("*"):
            if (el.localName or el.tagName) == "trk":
                for child in el.childNodes:
                    if child.nodeType != child.ELEMENT_NODE:
                        continue
                    local = child.localName or child.tagName
                    if name == "" and local == "name":
                        name = _element_text(child)
                    elif track_type == "" and local == "type":
                        track_type = _element_text(child)
                break

        points: list[dict[str, Any]] = []
        for el in doc.getElementsByTagName("*"):
            local = el.localName or el.tagName
            if local not in ("trkpt", "rtept"):
                continue

            if not el.hasAttribute("lat") or not el.hasAttribute("lon"):
                continue

            try:
                lat = float(el.getAttribute("lat"))
                lon = float(el.getAttribute("lon"))
            except ValueError:
                continue

            point: dict[str, Any] = {
                "lat": lat,
                "lon": lon,
                "ele": None,
                "time": None,
                "hr": None,
                "cad": None,
                "power": None,
                "atemp": None,
            }

            for child in el.childNodes:
                if child.nodeType != child.ELEMENT_NODE:
                    continue
                child_local = child.localName or child.tagName
                text = _element_text(child)
                if child_local == "ele" and text != "":
                    try:
                        point["ele"] = float(text)
                    except ValueError:
                        pass
                elif child_local == "time" and text != "":
                    point["time"] = _parse_iso_timestamp(text)
                elif child_local == "extensions":
                    self._extract_sensors(child, point)

            points.append(point)

        return {
            "creator": creator,
            "name": name,
            "type": track_type,
            "points": points,
        }

    def encode_track(
        self, track: dict[str, Any], include_sensors: bool = False
    ) -> tuple[bytes, int]:
        points: list[dict[str, Any]] = track.get("points", [])
        has_ele = False
        has_time = False
        has_sensors = False

        for point in points:
            if point["ele"] is not None:
                has_ele = True
            if point["time"] is not None:
                has_time = True
            if include_sensors and (
                point["hr"] is not None
                or point["cad"] is not None
                or point["power"] is not None
                or point["atemp"] is not None
            ):
                has_sensors = True

        flags = FLAG_DELTA
        if has_ele:
            flags |= FLAG_ELE
        if has_time:
            flags |= FLAG_TIME
        if has_sensors:
            flags |= FLAG_SENSORS

        out = bytearray()
        encode_string(str(track.get("creator", "")), out)
        encode_string(str(track.get("name", "")), out)
        encode_string(str(track.get("type", "")), out)
        encode_unsigned(len(points), out)

        lats: list[int] = []
        lons: list[int] = []
        eles: list[int | None] = []
        times: list[int | None] = []
        hrs: list[int | None] = []
        cads: list[int | None] = []
        powers: list[int | None] = []
        atemps: list[int | None] = []

        for point in points:
            lats.append(round(float(point["lat"]) * LAT_LON_SCALE))
            lons.append(round(float(point["lon"]) * LAT_LON_SCALE))
            eles.append(
                round(float(point["ele"]) * ELE_SCALE)
                if point["ele"] is not None
                else None
            )
            times.append(int(point["time"]) if point["time"] is not None else None)
            hrs.append(int(point["hr"]) if point["hr"] is not None else None)
            cads.append(int(point["cad"]) if point["cad"] is not None else None)
            powers.append(int(point["power"]) if point["power"] is not None else None)
            atemps.append(
                round(float(point["atemp"]) * TEMP_SCALE)
                if point["atemp"] is not None
                else None
            )

        self._encode_required_column(lats, out)
        self._encode_required_column(lons, out)

        if has_ele:
            self._encode_optional_column(eles, out)
        if has_time:
            self._encode_optional_column(times, out)
        if has_sensors:
            self._encode_optional_column(hrs, out)
            self._encode_optional_column(cads, out)
            self._encode_optional_column(powers, out)
            self._encode_optional_column(atemps, out)

        return bytes(out), flags

    def decode_track(self, payload: bytes, flags: int) -> dict[str, Any]:
        if (flags & FLAG_DELTA) == 0:
            raise InvalidFormatError("Missing delta flag in GPXM 2.0 header.")

        state = [0]
        creator = decode_string(payload, state)
        name = decode_string(payload, state)
        track_type = decode_string(payload, state)
        count = decode_unsigned(payload, state)

        lats = self._decode_required_column(payload, state, count)
        lons = self._decode_required_column(payload, state, count)

        has_ele = (flags & FLAG_ELE) != 0
        has_time = (flags & FLAG_TIME) != 0
        has_sensors = (flags & FLAG_SENSORS) != 0

        eles = (
            self._decode_optional_column(payload, state, count)
            if has_ele
            else [None] * count
        )
        times = (
            self._decode_optional_column(payload, state, count)
            if has_time
            else [None] * count
        )
        hrs = (
            self._decode_optional_column(payload, state, count)
            if has_sensors
            else [None] * count
        )
        cads = (
            self._decode_optional_column(payload, state, count)
            if has_sensors
            else [None] * count
        )
        powers = (
            self._decode_optional_column(payload, state, count)
            if has_sensors
            else [None] * count
        )
        atemps = (
            self._decode_optional_column(payload, state, count)
            if has_sensors
            else [None] * count
        )

        if state[0] != len(payload):
            raise InvalidFormatError("Trailing bytes found in GPXM 2.0 delta payload.")

        points: list[dict[str, Any]] = []
        for i in range(count):
            points.append(
                {
                    "lat": lats[i] / LAT_LON_SCALE,
                    "lon": lons[i] / LAT_LON_SCALE,
                    "ele": eles[i] / ELE_SCALE if eles[i] is not None else None,
                    "time": times[i],
                    "hr": hrs[i],
                    "cad": cads[i],
                    "power": powers[i],
                    "atemp": atemps[i] / TEMP_SCALE if atemps[i] is not None else None,
                }
            )

        return {
            "creator": creator,
            "name": name,
            "type": track_type,
            "points": points,
        }

    def build_gpx_xml(self, track: dict[str, Any]) -> str:
        creator = str(track.get("creator") or "GPXM 2.0")
        name = str(track.get("name") or "")
        track_type = str(track.get("type") or "")
        points: list[dict[str, Any]] = track.get("points", [])

        has_tpx = any(
            p["hr"] is not None or p["cad"] is not None or p["atemp"] is not None
            for p in points
        )
        has_power = any(p["power"] is not None for p in points)

        lines = ['<?xml version="1.0" encoding="UTF-8"?>']
        root_tag = (
            f'<gpx version="1.1" creator={quoteattr(creator)} '
            f'xmlns="http://www.topografix.com/GPX/1/1"'
        )
        if has_tpx:
            root_tag += ' xmlns:gpxtpx="http://www.garmin.com/xmlschemas/TrackPointExtension/v1"'
        if has_power:
            root_tag += ' xmlns:pwr="http://www.garmin.com/xmlschemas/PowerExtension/v1"'
        root_tag += ">"
        lines.append(root_tag)
        lines.append("  <trk>")

        if name != "":
            lines.append(f"    <name>{escape(name)}</name>")
        if track_type != "":
            lines.append(f"    <type>{escape(track_type)}</type>")

        lines.append("    <trkseg>")
        for point in points:
            lat = f'{float(point["lat"]):.7f}'
            lon = f'{float(point["lon"]):.7f}'
            lines.append(f'      <trkpt lat="{lat}" lon="{lon}">')

            if point["ele"] is not None:
                lines.append(f'        <ele>{float(point["ele"]):.1f}</ele>')
            if point["time"] is not None:
                lines.append(f'        <time>{_format_iso_seconds(int(point["time"]))}</time>')

            point_has_tpx = (
                point["hr"] is not None
                or point["cad"] is not None
                or point["atemp"] is not None
            )
            if point_has_tpx or point["power"] is not None:
                lines.append("        <extensions>")
                if point_has_tpx:
                    lines.append("          <gpxtpx:TrackPointExtension>")
                    if point["atemp"] is not None:
                        lines.append(
                            f'            <gpxtpx:atemp>{float(point["atemp"]):.1f}</gpxtpx:atemp>'
                        )
                    if point["hr"] is not None:
                        lines.append(f'            <gpxtpx:hr>{int(point["hr"])}</gpxtpx:hr>')
                    if point["cad"] is not None:
                        lines.append(f'            <gpxtpx:cad>{int(point["cad"])}</gpxtpx:cad>')
                    lines.append("          </gpxtpx:TrackPointExtension>")
                if point["power"] is not None:
                    lines.append(
                        f'          <pwr:PowerInWatts>{int(point["power"])}</pwr:PowerInWatts>'
                    )
                lines.append("        </extensions>")

            lines.append("      </trkpt>")

        lines.append("    </trkseg>")
        lines.append("  </trk>")
        lines.append("</gpx>")

        return "\n".join(lines) + "\n"

    def _extract_sensors(self, node: minidom.Element, point: dict[str, Any]) -> None:
        for child in node.childNodes:
            if child.nodeType != child.ELEMENT_NODE:
                continue

            ns = child.namespaceURI or ""
            local = child.localName or child.tagName
            text = _element_text(child)

            try:
                if ns in TRACK_POINT_EXT_NAMESPACES:
                    if local == "hr" and text != "":
                        point["hr"] = int(text)
                    elif local == "cad" and text != "":
                        point["cad"] = int(text)
                    elif local == "atemp" and text != "":
                        point["atemp"] = float(text)
                elif ns == GARMIN_POWER_NAMESPACE and local == "PowerInWatts" and text != "":
                    point["power"] = int(text)
                elif ns == CLUETRUST_NAMESPACE:
                    if local == "hr" and text != "":
                        point["hr"] = int(text)
                    elif local == "cadence" and text != "":
                        point["cad"] = int(text)
                    elif local == "temp" and text != "":
                        point["atemp"] = float(text)
                elif local == "power" and text != "":
                    point["power"] = int(text)
            except ValueError:
                pass

            if child.hasChildNodes():
                self._extract_sensors(child, point)

    def _encode_required_column(self, values: list[int], target: bytearray) -> None:
        prev = 0
        for value in values:
            encode_signed(value - prev, target)
            prev = value

    def _decode_required_column(
        self, data: bytes, state: list[int], count: int
    ) -> list[int]:
        values: list[int] = []
        prev = 0
        for _ in range(count):
            current = prev + decode_signed(data, state)
            values.append(current)
            prev = current
        return values

    def _encode_optional_column(
        self, values: list[int | None], target: bytearray
    ) -> None:
        bitmap_length = (len(values) + 7) // 8
        bitmap = bytearray(bitmap_length)

        for idx, value in enumerate(values):
            if value is not None:
                bitmap[idx >> 3] |= 1 << (idx & 7)

        target.extend(bitmap)

        prev = 0
        for value in values:
            if value is None:
                continue
            encode_signed(value - prev, target)
            prev = value

    def _decode_optional_column(
        self, data: bytes, state: list[int], count: int
    ) -> list[int | None]:
        bitmap_length = (count + 7) // 8
        offset = state[0]
        if offset + bitmap_length > len(data):
            raise InvalidFormatError("Unexpected end of column bitmap.")

        bitmap = data[offset : offset + bitmap_length]
        state[0] = offset + bitmap_length

        values: list[int | None] = []
        prev = 0
        for idx in range(count):
            present = (bitmap[idx >> 3] & (1 << (idx & 7))) != 0
            if not present:
                values.append(None)
                continue
            current = prev + decode_signed(data, state)
            values.append(current)
            prev = current

        return values