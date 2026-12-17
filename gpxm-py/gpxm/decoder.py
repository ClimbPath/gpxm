import zlib

from .checksum import verify_crc32
from .exceptions import CompressionError, InvalidFormatError
from .header import HEADER_SIZE, Header

DEFAULT_MAX_OUTPUT_SIZE = 64 * 1024 * 1024


class Decoder:
    def __init__(self, max_output_size: int = DEFAULT_MAX_OUTPUT_SIZE) -> None:
        if not isinstance(max_output_size, int) or isinstance(max_output_size, bool) or max_output_size < 0:
            raise InvalidFormatError("max_output_size must be a non-negative integer.")
        self.max_output_size = max_output_size

    def decode(self, gpxm_data: bytes) -> bytes:
        if not isinstance(gpxm_data, (bytes, bytearray, memoryview)):
            raise InvalidFormatError("Input must be bytes.")

        raw = bytes(gpxm_data)
        header = Header.from_binary(raw)

        if header.original_size > self.max_output_size:
            raise InvalidFormatError("Header original size exceeds allowed limit.")

        payload = raw[HEADER_SIZE:]
        if len(payload) != header.compressed_size:
            raise InvalidFormatError("Payload length does not match header compressed size.")

        try:
            decompressor = zlib.decompressobj(-zlib.MAX_WBITS)
            decompressed = decompressor.decompress(payload, header.original_size + 1)
            if len(decompressed) > header.original_size:
                raise InvalidFormatError("Decompressed payload exceeds header original size.")
            remaining = decompressor.flush()
        except zlib.error as exc:
            raise CompressionError("Failed to inflate GPXM payload.") from exc

        if remaining:
            decompressed += remaining

        if decompressor.unconsumed_tail or len(decompressed) > header.original_size:
            raise InvalidFormatError("Decompressed payload exceeds header original size.")

        if not decompressor.eof or decompressor.unused_data:
            raise InvalidFormatError("Invalid or trailing data in GPXM payload.")

        if len(decompressed) != header.original_size:
            raise InvalidFormatError("Decompressed length does not match header original size.")

        if not verify_crc32(decompressed, header.checksum):
            raise InvalidFormatError("Checksum verification failed.")

        return decompressed

    def inspect(self, gpxm_data: bytes) -> Header:
        if not isinstance(gpxm_data, (bytes, bytearray, memoryview)):
            raise InvalidFormatError("Input must be bytes.")
        return Header.from_binary(bytes(gpxm_data))