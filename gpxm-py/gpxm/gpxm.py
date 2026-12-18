from __future__ import annotations

from pathlib import Path

from .decoder import DEFAULT_MAX_OUTPUT_SIZE, Decoder
from .encoder import DEFAULT_LEVEL, Encoder
from .exceptions import InvalidFormatError, IOException
from .exporter import Exporter
from .header import HEADER_SIZE, HEADER_VERSION_2, Header
from .options import Options


class GPXM:
    def __init__(
        self,
        encoder: Encoder | None = None,
        decoder: Decoder | None = None,
        exporter: Exporter | None = None,
        max_output_size: int = DEFAULT_MAX_OUTPUT_SIZE,
    ) -> None:
        self._encoder = encoder or Encoder()
        self._decoder = decoder or Decoder(max_output_size=max_output_size)
        self._exporter = exporter or Exporter()

    def encode(
        self,
        gpx_data: bytes | str,
        level: int = DEFAULT_LEVEL,
        options: Options | None = None,
    ) -> bytes:
        return self._encoder.encode(gpx_data, level=level, options=options)

    def encode_v2(
        self,
        gpx_data: bytes | str,
        level: int = DEFAULT_LEVEL,
        include_sensors: bool = False,
    ) -> bytes:
        return self._encoder.encode_v2(
            gpx_data, level=level, include_sensors=include_sensors
        )

    def decode(self, gpxm_data: bytes | bytearray | memoryview) -> bytes:
        return self._decoder.decode(gpxm_data)

    def decode_text(self, gpxm_data: bytes | bytearray | memoryview) -> str:
        return self._decoder.decode_text(gpxm_data)

    def inspect(self, gpxm_data: bytes | bytearray | memoryview) -> Header:
        return self._decoder.inspect(gpxm_data)

    def verify(self, gpxm_data: bytes | bytearray | memoryview) -> Header:
        header, _ = self._decoder.decode_raw(gpxm_data)
        return header

    def upgrade(
        self,
        gpxm_v1_data: bytes | bytearray | memoryview,
        level: int = DEFAULT_LEVEL,
        include_sensors: bool = False,
    ) -> bytes:
        header, payload = self._decoder.decode_raw(gpxm_v1_data)
        if header.version == HEADER_VERSION_2:
            return bytes(gpxm_v1_data)
        return self._encoder.encode_v2(
            payload, level=level, include_sensors=include_sensors
        )

    def to_geojson(self, gpxm_data: bytes | bytearray | memoryview) -> str:
        return self._exporter.to_geojson(self._decoder.decode_track(gpxm_data))

    def to_polyline(self, gpxm_data: bytes | bytearray | memoryview) -> str:
        return self._exporter.to_polyline(self._decoder.decode_track(gpxm_data))

    def to_csv(self, gpxm_data: bytes | bytearray | memoryview) -> str:
        return self._exporter.to_csv(self._decoder.decode_track(gpxm_data))

    def encode_file(
        self,
        input_path: str | Path,
        output_path: str | Path,
        level: int = DEFAULT_LEVEL,
        options: Options | None = None,
    ) -> Header:
        data = self._read_file(input_path)
        encoded = self.encode(data, level=level, options=options)
        self._write_file(output_path, encoded)
        return Header.from_binary(encoded)

    def encode_v2_file(
        self,
        input_path: str | Path,
        output_path: str | Path,
        level: int = DEFAULT_LEVEL,
        include_sensors: bool = False,
    ) -> Header:
        data = self._read_file(input_path)
        encoded = self.encode_v2(
            data, level=level, include_sensors=include_sensors
        )
        self._write_file(output_path, encoded)
        return Header.from_binary(encoded)

    def decode_file(
        self, input_path: str | Path, output_path: str | Path
    ) -> Header:
        data = self._read_file(input_path)
        header = Header.from_binary(data)
        decoded = self.decode(data)
        self._write_file(output_path, decoded)
        return header

    def upgrade_file(
        self,
        input_path: str | Path,
        output_path: str | Path,
        level: int = DEFAULT_LEVEL,
        include_sensors: bool = False,
    ) -> Header:
        data = self._read_file(input_path)
        upgraded = self.upgrade(data, level=level, include_sensors=include_sensors)
        self._write_file(output_path, upgraded)
        return Header.from_binary(upgraded)

    def verify_file(self, input_path: str | Path) -> Header:
        return self.verify(self._read_file(input_path))

    def export_file(
        self, format_name: str, input_path: str | Path, output_path: str | Path
    ) -> None:
        data = self._read_file(input_path)
        fmt = format_name.lower()
        if fmt == "geojson":
            content = self.to_geojson(data)
        elif fmt == "polyline":
            content = self.to_polyline(data)
        elif fmt == "csv":
            content = self.to_csv(data)
        else:
            raise InvalidFormatError(f"Unsupported export format: {format_name}")
        self._write_file(output_path, content.encode("utf-8"))

    def inspect_file(self, input_path: str | Path) -> Header:
        path = Path(input_path)
        try:
            with path.open("rb") as handle:
                header_bytes = handle.read(HEADER_SIZE)
        except OSError as exc:
            raise IOException(f"Unable to read header from file: {path}") from exc
        return Header.from_binary(header_bytes)

    def _read_file(self, path: str | Path) -> bytes:
        file_path = Path(path)
        try:
            return file_path.read_bytes()
        except OSError as exc:
            raise IOException(f"Failed to read file: {file_path}") from exc

    def _write_file(self, path: str | Path, content: bytes) -> None:
        file_path = Path(path)
        try:
            file_path.write_bytes(content)
        except OSError as exc:
            raise IOException(f"Failed to write file: {file_path}") from exc