from __future__ import annotations

import json
from datetime import datetime, timezone
from typing import Any


def _format_iso_seconds(timestamp: int) -> str:
    return datetime.fromtimestamp(timestamp, tz=timezone.utc).strftime(
        "%Y-%m-%dT%H:%M:%SZ"
    )


def _encode_polyline_value(value: int) -> str:
    v = ~(value << 1) if value < 0 else (value << 1)
    out: list[str] = []

    while v >= 0x20:
        out.append(chr((0x20 | (v & 0x1F)) + 63))
        v >>= 5

    out.append(chr(v + 63))
    return "".join(out)


class Exporter:
    def to_geojson(self, track: dict[str, Any]) -> str:
        points: list[dict[str, Any]] = track.get("points", [])
        coordinates: list[list[float]] = []

        for point in points:
            coord = [float(point["lon"]), float(point["lat"])]
            if point["ele"] is not None:
                coord.append(float(point["ele"]))
            coordinates.append(coord)

        collection = {
            "type": "FeatureCollection",
            "features": [
                {
                    "type": "Feature",
                    "properties": {
                        "name": str(track.get("name") or ""),
                        "type": str(track.get("type") or ""),
                        "creator": str(track.get("creator") or ""),
                        "points": len(points),
                    },
                    "geometry": {
                        "type": "LineString",
                        "coordinates": coordinates,
                    },
                }
            ],
        }

        return json.dumps(collection, ensure_ascii=False, separators=(",", ":"))

    def to_polyline(self, track: dict[str, Any]) -> str:
        points: list[dict[str, Any]] = track.get("points", [])
        encoded: list[str] = []
        prev_lat = 0
        prev_lon = 0

        for point in points:
            lat = round(float(point["lat"]) * 100000)
            lon = round(float(point["lon"]) * 100000)

            encoded.append(_encode_polyline_value(lat - prev_lat))
            encoded.append(_encode_polyline_value(lon - prev_lon))

            prev_lat = lat
            prev_lon = lon

        return "".join(encoded)

    def to_csv(self, track: dict[str, Any]) -> str:
        lines = ["lat,lon,ele,time,hr,cad,power,atemp"]
        for point in track.get("points", []):
            lines.append(
                ",".join(
                    [
                        f'{float(point["lat"]):.7f}',
                        f'{float(point["lon"]):.7f}',
                        f'{float(point["ele"]):.1f}' if point["ele"] is not None else "",
                        _format_iso_seconds(int(point["time"]))
                        if point["time"] is not None
                        else "",
                        str(int(point["hr"])) if point["hr"] is not None else "",
                        str(int(point["cad"])) if point["cad"] is not None else "",
                        str(int(point["power"])) if point["power"] is not None else "",
                        f'{float(point["atemp"]):.1f}'
                        if point["atemp"] is not None
                        else "",
                    ]
                )
            )

        return "\n".join(lines) + "\n"