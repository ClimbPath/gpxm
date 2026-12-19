from __future__ import annotations

import zlib

from .checksum import crc32
from .cleaner import Cleaner
from .delta_codec import DeltaCodec
from .exceptions import CompressionError, InvalidFormatError
from .header import DEFAULT_FLAGS, MAX_UINT32, VERSION_1, VERSION_2, Header
from .options import Options


class Encoder:
    DEFAULT_LEVEL = 6

    def __init__(self, cleaner: Cleaner | None = None, delta_codec: DeltaCodec | None = None) -> None:
        self.cleaner = cleaner or Cleaner()
        self.delta_codec = delta_codec or DeltaCodec()

    def encode(
        self,
        gpx_data: bytes | str,
        level: int = DEFAULT_LEVEL,
        options: Options | None = None,
    ) -> bytes:
        self._assert_valid_level(level)
        raw = self._to_bytes(gpx_data)
        opts = options or Options.preserve()
        if opts.should_clean():
            cleaned = self.cleaner.clean(raw.decode("utf-8"), opts)
            payload = cleaned.encode("utf-8")
        else:
            payload = raw
        return self._compress_and_pack(payload, level, VERSION_1, DEFAULT_FLAGS)

    def encode_v2(
        self,
        gpx_data: bytes | str,
        level: int = DEFAULT_LEVEL,
        include_sensors: bool | Options = False,
        options: Options | None = None,
    ) -> bytes:
        self._assert_valid_level(level)
        raw = self._to_bytes(gpx_data)
        if options is not None:
            opts = options
        elif isinstance(include_sensors, Options):
            opts = include_sensors
        else:
            opts = Options(include_ele=True, include_time=True, include_sensors=bool(include_sensors))
        track = self.delta_codec.parse_gpx(raw)
        payload, flags = self.delta_codec.encode_track(track, opts)
        return self._compress_and_pack(payload, level, VERSION_2, flags)

    def _compress_and_pack(self, payload: bytes, level: int, version: int, flags: int) -> bytes:
        if len(payload) > MAX_UINT32:
            raise InvalidFormatError("Input data exceeds maximum supported size.")
        try:
            comp = zlib.compressobj(level=level, method=zlib.DEFLATED, wbits=-15)
            compressed = comp.compress(payload) + comp.flush()
        except zlib.error as exc:
            raise CompressionError("Failed to deflate GPXM payload.") from exc
        if len(compressed) > MAX_UINT32:
            raise InvalidFormatError("Compressed payload exceeds maximum supported size.")
        checksum = crc32(payload)
        header = Header(len(payload), len(compressed), checksum, version, flags)
        return header.to_binary() + compressed

    def _to_bytes(self, data: bytes | str) -> bytes:
        if isinstance(data, bytes):
            return data
        if isinstance(data, bytearray):
            return bytes(data)
        if isinstance(data, str):
            return data.encode("utf-8")
        raise InvalidFormatError("Input GPX data must be bytes or str.")

    def _assert_valid_level(self, level: int) -> None:
        if not isinstance(level, int) or isinstance(level, bool) or level < 0 or level > 9:
            raise InvalidFormatError("Compression level must be between 0 and 9.")