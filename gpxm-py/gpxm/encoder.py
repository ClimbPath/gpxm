import zlib

from .checksum import crc32
from .cleaner import Cleaner
from .exceptions import CompressionError, InvalidFormatError
from .header import MAX_UINT32, Header
from .options import Options

DEFAULT_LEVEL = 6


class Encoder:
    def __init__(self, cleaner: Cleaner | None = None) -> None:
        self.cleaner = cleaner if cleaner is not None else Cleaner()

    def encode(
        self,
        gpx_data: bytes | str,
        level: int = DEFAULT_LEVEL,
        options: Options | None = None,
    ) -> bytes:
        if not isinstance(level, int) or isinstance(level, bool) or not (0 <= level <= 9):
            raise InvalidFormatError("Compression level must be between 0 and 9.")

        if isinstance(gpx_data, str):
            raw = gpx_data.encode("utf-8")
        elif isinstance(gpx_data, (bytes, bytearray, memoryview)):
            raw = bytes(gpx_data)
        else:
            raise InvalidFormatError("Input must be bytes or str.")

        payload_input = (
            self.cleaner.clean(raw, options)
            if options is not None and options.should_clean()
            else raw
        )

        original_size = len(payload_input)
        if original_size > MAX_UINT32:
            raise InvalidFormatError("Input GPX data exceeds maximum supported size.")

        try:
            compressor = zlib.compressobj(level, zlib.DEFLATED, -zlib.MAX_WBITS)
            compressed = compressor.compress(payload_input) + compressor.flush()
        except zlib.error as exc:
            raise CompressionError("Failed to deflate GPX data.") from exc

        compressed_size = len(compressed)
        if compressed_size > MAX_UINT32:
            raise InvalidFormatError("Compressed payload exceeds maximum supported size.")

        checksum = crc32(payload_input)
        header = Header(
            original_size=original_size,
            compressed_size=compressed_size,
            checksum=checksum,
        )
        return header.to_binary() + compressed