from __future__ import annotations

import math
import sys
from datetime import datetime, timezone
from pathlib import Path

from .decoder import DEFAULT_MAX_OUTPUT_SIZE, Decoder
from .encoder import Encoder
from .exceptions import IOErrorGPXM
from .exporter import Exporter
from .header import HEADER_SIZE, VERSION_2, Header
from .options import Options


class GPXM:
    VERSION = "2.0.0"

    def __init__(
        self,
        max_output_size: int = DEFAULT_MAX_OUTPUT_SIZE,
        encoder: Encoder | None = None,
        decoder: Decoder | None = None,
        exporter: Exporter | None = None,
    ) -> None:
        self.encoder = encoder or Encoder()
        self.decoder = decoder or Decoder(max_output_size=max_output_size)
        self.exporter = exporter or Exporter()

    def encode(
        self,
        gpx_data: bytes | str,
        level: int = Encoder.DEFAULT_LEVEL,
        options: Options | None = None,
    ) -> bytes:
        return self.encoder.encode(gpx_data, level=level, options=options)

    def encode_v2(
        self,
        gpx_data: bytes | str,
        level: int = Encoder.DEFAULT_LEVEL,
        include_sensors: bool | Options = False,
        options: Options | None = None,
    ) -> bytes:
        return self.encoder.encode_v2(
            gpx_data,
            level=level,
            include_sensors=include_sensors,
            options=options,
        )

    def decode(self, gpxm_data: bytes) -> bytes:
        return self.decoder.decode(gpxm_data)

    def decode_text(self, gpxm_data: bytes) -> str:
        return self.decode(gpxm_data).decode("utf-8")

    def inspect(self, gpxm_data: bytes) -> Header:
        return self.decoder.inspect(gpxm_data)

    def verify(self, gpxm_data: bytes) -> Header:
        header, _ = self.decoder.decode_raw(gpxm_data)
        return header

    def upgrade(
        self,
        gpxm_data: bytes,
        level: int = Encoder.DEFAULT_LEVEL,
        include_sensors: bool | Options = False,
        options: Options | None = None,
    ) -> bytes:
        header, payload = self.decoder.decode_raw(gpxm_data)
        if header.version == VERSION_2:
            return gpxm_data
        return self.encoder.encode_v2(
            payload,
            level=level,
            include_sensors=include_sensors,
            options=options,
        )

    def stats(self, gpxm_data: bytes) -> dict:
        header, _ = self.decoder.decode_raw(gpxm_data)
        track = self.decoder.decode_track(gpxm_data)
        points = track.get("points", [])
        count = len(points)

        distance_meters = 0.0
        min_lat: float | None = None
        max_lat: float | None = None
        min_lon: float | None = None
        max_lon: float | None = None
        min_ele: float | None = None
        max_ele: float | None = None
        ele_gain = 0.0
        ele_loss = 0.0
        prev_ele: float | None = None
        start_time: int | None = None
        end_time: int | None = None
        buckets: dict[str, list[float]] = {
            "hr": [],
            "cad": [],
            "power": [],
            "atemp": [],
        }

        for i, pt in enumerate(points):
            lat = float(pt["lat"])
            lon = float(pt["lon"])
            min_lat = lat if min_lat is None else min(min_lat, lat)
            max_lat = lat if max_lat is None else max(max_lat, lat)
            min_lon = lon if min_lon is None else min(min_lon, lon)
            max_lon = lon if max_lon is None else max(max_lon, lon)

            if i > 0:
                prev = points[i - 1]
                distance_meters += self._haversine(
                    float(prev["lat"]), float(prev["lon"]), lat, lon
                )

            ele = pt.get("ele")
            if ele is not None:
                val = float(ele)
                min_ele = val if min_ele is None else min(min_ele, val)
                max_ele = val if max_ele is None else max(max_ele, val)
                if prev_ele is not None:
                    diff = val - prev_ele
                    if diff > 0:
                        ele_gain += diff
                    elif diff < 0:
                        ele_loss += abs(diff)
                prev_ele = val

            ts = pt.get("time")
            if ts is not None:
                t_int = int(ts)
                start_time = t_int if start_time is None else min(start_time, t_int)
                end_time = t_int if end_time is None else max(end_time, t_int)

            for key in ("hr", "cad", "power", "atemp"):
                v = pt.get(key)
                if v is not None:
                    buckets[key].append(float(v))

        duration = max(0, end_time - start_time) if start_time is not None and end_time is not None else None

        sensors: dict[str, dict] = {}
        for key, vals in buckets.items():
            if vals:
                sensors[key] = {
                    "min": min(vals),
                    "max": max(vals),
                    "avg": round(sum(vals) / len(vals), 1),
                }

        return {
            "version": header.version,
            "flags": f"0x{header.flags:02X}",
            "originalSize": header.original_size,
            "compressedSize": header.compressed_size,
            "totalSize": header.compressed_size + HEADER_SIZE,
            "crc32": f"{header.checksum:08X}",
            "creator": str(track.get("creator", "")),
            "name": str(track.get("name", "")),
            "type": str(track.get("type", "")),
            "points": count,
            "distanceKm": round(distance_meters / 1000.0, 3),
            "bounds": (
                {
                    "minLat": min_lat,
                    "maxLat": max_lat,
                    "minLon": min_lon,
                    "maxLon": max_lon,
                }
                if count > 0
                else None
            ),
            "elevation": (
                {
                    "min": round(min_ele, 2),
                    "max": round(max_ele, 2),
                    "gain": round(ele_gain, 2),
                    "loss": round(ele_loss, 2),
                }
                if min_ele is not None and max_ele is not None
                else None
            ),
            "time": (
                {
                    "start": datetime.fromtimestamp(start_time, tz=timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
                    "end": datetime.fromtimestamp(end_time, tz=timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
                    "durationSeconds": duration,
                }
                if start_time is not None and end_time is not None
                else None
            ),
            "sensors": sensors,
        }

    def to_geojson(self, gpxm_data: bytes) -> str:
        return self.exporter.to_geojson(self.decoder.decode_track(gpxm_data))

    def to_polyline(self, gpxm_data: bytes) -> str:
        return self.exporter.to_polyline(self.decoder.decode_track(gpxm_data))

    def to_csv(self, gpxm_data: bytes) -> str:
        return self.exporter.to_csv(self.decoder.decode_track(gpxm_data))

    def encode_file(
        self,
        input_path: str | Path,
        output_path: str | Path,
        level: int = Encoder.DEFAULT_LEVEL,
        options: Options | None = None,
    ) -> Header:
        data = self._read_bytes(input_path)
        encoded = self.encode(data, level=level, options=options)
        self._write_bytes(output_path, encoded)
        return Header.from_binary(encoded)

    def encode_v2_file(
        self,
        input_path: str | Path,
        output_path: str | Path,
        level: int = Encoder.DEFAULT_LEVEL,
        include_sensors: bool | Options = False,
        options: Options | None = None,
    ) -> Header:
        data = self._read_bytes(input_path)
        encoded = self.encode_v2(
            data, level=level, include_sensors=include_sensors, options=options
        )
        self._write_bytes(output_path, encoded)
        return Header.from_binary(encoded)

    def decode_file(self, input_path: str | Path, output_path: str | Path) -> Header:
        data = self._read_bytes(input_path)
        header = Header.from_binary(data)
        decoded = self.decode(data)
        self._write_bytes(output_path, decoded)
        return header

    def inspect_file(self, input_path: str | Path) -> Header:
        return self.inspect(self._read_bytes(input_path))

    def verify_file(self, input_path: str | Path) -> Header:
        return self.verify(self._read_bytes(input_path))

    def stats_file(self, input_path: str | Path) -> dict:
        return self.stats(self._read_bytes(input_path))

    def upgrade_file(
        self,
        input_path: str | Path,
        output_path: str | Path,
        level: int = Encoder.DEFAULT_LEVEL,
        include_sensors: bool | Options = False,
        options: Options | None = None,
    ) -> Header:
        data = self._read_bytes(input_path)
        upgraded = self.upgrade(
            data, level=level, include_sensors=include_sensors, options=options
        )
        self._write_bytes(output_path, upgraded)
        return Header.from_binary(upgraded)

    def export_file(self, fmt: str, input_path: str | Path, output_path: str | Path) -> None:
        data = self._read_bytes(input_path)
        target = fmt.lower()
        if target == "geojson":
            content = self.to_geojson(data)
        elif target == "polyline":
            content = self.to_polyline(data)
        elif target == "csv":
            content = self.to_csv(data)
        else:
            raise ValueError(f"Unsupported export format: {fmt}")
        self._write_bytes(output_path, content.encode("utf-8"))

    @classmethod
    def version_info(cls) -> dict:
        return {
            "name": "gpxm",
            "version": cls.VERSION,
            "implementation": "gpxm-py",
            "runtime": f"Python {sys.version.split()[0]}",
            "formats": ["1.0", "2.0"],
        }

    def _read_bytes(self, path: str | Path) -> bytes:
        try:
            return Path(path).read_bytes()
        except OSError as exc:
            raise IOErrorGPXM(f"Failed to read file: {path}") from exc

    def _write_bytes(self, path: str | Path, data: bytes) -> None:
        try:
            target = Path(path)
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        except OSError as exc:
            raise IOErrorGPXM(f"Failed to write file: {path}") from exc

    def _haversine(self, lat1: float, lon1: float, lat2: float, lon2: float) -> float:
        r = 6_371_000.0
        p1 = math.radians(lat1)
        p2 = math.radians(lat2)
        dp = math.radians(lat2 - lat1)
        dl = math.radians(lon2 - lon1)
        a = math.sin(dp / 2) ** 2 + math.cos(p1) * math.cos(p2) * math.sin(dl / 2) ** 2
        return 2 * r * math.asin(min(1.0, math.sqrt(a)))