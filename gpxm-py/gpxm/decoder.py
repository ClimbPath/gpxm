from __future__ import annotations

import zlib
from typing import Any

from .checksum import crc32
from .delta_codec import DeltaCodec
from .exceptions import CompressionError, InvalidFormatError
from .header import HEADER_SIZE, HEADER_VERSION_1, HEADER_VERSION_2, Header

DEFAULT_MAX_OUTPUT_SIZE = 67108864


class Decoder:
    def __init__(
        self,
        max_output_size: int = DEFAULT_MAX_OUTPUT_SIZE,
        delta_codec: DeltaCodec | None = None,
    ) -> None:
        self._max_output_size = max_output_size
        self._delta_codec = delta_codec or DeltaCodec()

    def inspect(self, gpxm_data: bytes | bytearray | memoryview) -> Header:
        return Header.from_binary(gpxm_data)

    def decode_raw(
        self, gpxm_data: bytes | bytearray | memoryview
    ) -> tuple[Header, bytes]:
        header = Header.from_binary(gpxm_data)

        if header.original_size > self._max_output_size:
            raise InvalidFormatError(
                "Declared original size exceeds configured maximum output limit."
            )

        actual_payload_size = len(gpxm_data) - HEADER_SIZE
        if actual_payload_size != header.compressed_size:
            raise InvalidFormatError(
                "Payload length does not match header compressed size."
            )

        payload = bytes(gpxm_data[HEADER_SIZE : HEADER_SIZE + header.compressed_size])

        try:
            decompressor = zlib.decompressobj(-zlib.MAX_WBITS)
            decompressed = decompressor.decompress(payload, header.original_size + 1)
            decompressed += decompressor.flush()
        except zlib.error as exc:
            raise CompressionError("Failed to inflate GPXM payload.") from exc

        if decompressor.unconsumed_tail or decompressor.unused_data:
            raise InvalidFormatError(
                "Unexpected trailing or unconsumed data in DEFLATE stream."
            )

        if len(decompressed) != header.original_size:
            raise InvalidFormatError(
                "Decompressed size does not match header original size."
            )

        if crc32(decompressed) != header.checksum:
            raise InvalidFormatError("CRC-32 checksum mismatch.")

        return header, decompressed

    def decode(self, gpxm_data: bytes | bytearray | memoryview) -> bytes:
        header, payload = self.decode_raw(gpxm_data)

        if header.version == HEADER_VERSION_1:
            return payload

        track = self._delta_codec.decode_track(payload, header.flags)
        return self._delta_codec.build_gpx_xml(track).encode("utf-8")

    def decode_text(self, gpxm_data: bytes | bytearray | memoryview) -> str:
        return self.decode(gpxm_data).decode("utf-8")

    def decode_track(
        self, gpxm_data: bytes | bytearray | memoryview
    ) -> dict[str, Any]:
        header, payload = self.decode_raw(gpxm_data)

        if header.version == HEADER_VERSION_2:
            return self._delta_codec.decode_track(payload, header.flags)

        return self._delta_codec.parse_gpx(payload)