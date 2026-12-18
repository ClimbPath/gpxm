from __future__ import annotations

import zlib

from .checksum import crc32
from .cleaner import Cleaner
from .delta_codec import DeltaCodec
from .exceptions import CompressionError, InvalidFormatError
from .header import (
    HEADER_FLAGS,
    HEADER_VERSION_1,
    HEADER_VERSION_2,
    MAX_UINT32,
    Header,
)
from .options import Options

DEFAULT_LEVEL = 6


class Encoder:
    def __init__(
        self,
        cleaner: Cleaner | None = None,
        delta_codec: DeltaCodec | None = None,
    ) -> None:
        self._cleaner = cleaner or Cleaner()
        self._delta_codec = delta_codec or DeltaCodec()

    def encode(
        self,
        gpx_data: bytes | str,
        level: int = DEFAULT_LEVEL,
        options: Options | None = None,
    ) -> bytes:
        self._assert_valid_level(level)

        if isinstance(gpx_data, str):
            raw_bytes = gpx_data.encode("utf-8")
        elif isinstance(gpx_data, (bytes, bytearray)):
            raw_bytes = bytes(gpx_data)
        else:
            raise InvalidFormatError("Input must be bytes or str.")

        payload_input = raw_bytes
        if options is not None and options.should_clean():
            xml_text = gpx_data if isinstance(gpx_data, str) else raw_bytes.decode("utf-8")
            cleaned = self._cleaner.clean(xml_text, options)
            payload_input = cleaned.encode("utf-8")

        return self._compress_and_pack(
            payload_input, level, HEADER_VERSION_1, HEADER_FLAGS
        )

    def encode_v2(
        self,
        gpx_data: bytes | str,
        level: int = DEFAULT_LEVEL,
        include_sensors: bool = False,
    ) -> bytes:
        self._assert_valid_level(level)

        if not isinstance(gpx_data, (str, bytes, bytearray)):
            raise InvalidFormatError("Input must be bytes or str.")

        track = self._delta_codec.parse_gpx(gpx_data)
        delta_payload, flags = self._delta_codec.encode_track(track, include_sensors)

        return self._compress_and_pack(delta_payload, level, HEADER_VERSION_2, flags)

    def _compress_and_pack(
        self, payload_input: bytes, level: int, version: int, flags: int
    ) -> bytes:
        original_size = len(payload_input)
        if original_size > MAX_UINT32:
            raise InvalidFormatError("Input data exceeds maximum supported size.")

        try:
            compressor = zlib.compressobj(level, zlib.DEFLATED, -zlib.MAX_WBITS)
            compressed = compressor.compress(payload_input) + compressor.flush()
        except zlib.error as exc:
            raise CompressionError("Failed to deflate payload data.") from exc

        compressed_size = len(compressed)
        if compressed_size > MAX_UINT32:
            raise InvalidFormatError("Compressed payload exceeds maximum supported size.")

        checksum = crc32(payload_input)
        header = Header(original_size, compressed_size, checksum, version, flags)

        return header.to_binary() + compressed

    def _assert_valid_level(self, level: int) -> None:
        if not isinstance(level, int) or isinstance(level, bool) or not (0 <= level <= 9):
            raise InvalidFormatError("Compression level must be between 0 and 9.")