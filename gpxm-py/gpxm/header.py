from dataclasses import dataclass
import struct

from .exceptions import InvalidFormatError

HEADER_MAGIC = b"GPXM"
HEADER_VERSION = 1
HEADER_FLAGS = 0
HEADER_SIZE = 18
MAX_UINT32 = 0xFFFFFFFF
HEADER_STRUCT = struct.Struct(">4sBBIII")


@dataclass(frozen=True)
class Header:
    original_size: int
    compressed_size: int
    checksum: int
    version: int = HEADER_VERSION
    flags: int = HEADER_FLAGS

    def __post_init__(self) -> None:
        if not (0 <= self.original_size <= MAX_UINT32):
            raise InvalidFormatError("Original size exceeds uint32 range.")
        if not (0 <= self.compressed_size <= MAX_UINT32):
            raise InvalidFormatError("Compressed size exceeds uint32 range.")
        if not (0 <= self.checksum <= MAX_UINT32):
            raise InvalidFormatError("Checksum exceeds uint32 range.")
        if self.version != HEADER_VERSION:
            raise InvalidFormatError(f"Unsupported GPXM version: {self.version}.")
        if self.flags != HEADER_FLAGS:
            raise InvalidFormatError(f"Unsupported GPXM flags: {self.flags}.")

    def to_binary(self) -> bytes:
        return HEADER_STRUCT.pack(
            HEADER_MAGIC,
            self.version,
            self.flags,
            self.original_size,
            self.compressed_size,
            self.checksum & MAX_UINT32,
        )

    @classmethod
    def from_binary(cls, data: bytes) -> "Header":
        if len(data) < HEADER_SIZE:
            raise InvalidFormatError("Input is shorter than the 18-byte GPXM header.")

        magic, version, flags, original_size, compressed_size, checksum = HEADER_STRUCT.unpack_from(data, 0)

        if magic != HEADER_MAGIC:
            raise InvalidFormatError("Invalid GPXM magic bytes.")

        return cls(
            original_size=original_size,
            compressed_size=compressed_size,
            checksum=checksum,
            version=version,
            flags=flags,
        )