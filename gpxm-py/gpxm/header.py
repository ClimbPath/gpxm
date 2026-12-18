from __future__ import annotations

import struct
from dataclasses import dataclass

from .exceptions import InvalidFormatError

HEADER_MAGIC = b"GPXM"
HEADER_VERSION_1 = 0x01
HEADER_VERSION_2 = 0x02
HEADER_VERSION = HEADER_VERSION_1
HEADER_FLAGS = 0x00
FLAG_DELTA = 0x01
FLAG_ELE = 0x02
FLAG_TIME = 0x04
FLAG_SENSORS = 0x08
HEADER_SIZE = 18
MAX_UINT32 = 4294967295
_HEADER_STRUCT = struct.Struct(">4sBBIII")


@dataclass(frozen=True)
class Header:
    original_size: int
    compressed_size: int
    checksum: int
    version: int = HEADER_VERSION_1
    flags: int = HEADER_FLAGS

    def __post_init__(self) -> None:
        if self.version not in (HEADER_VERSION_1, HEADER_VERSION_2):
            raise InvalidFormatError(f"Unsupported GPXM version: {self.version}")

        if self.version == HEADER_VERSION_1 and self.flags != 0:
            raise InvalidFormatError(
                f"Unsupported GPXM flags for version 1: 0x{self.flags:02X}"
            )

        if self.version == HEADER_VERSION_2 and (self.flags & ~0x0F) != 0:
            raise InvalidFormatError(
                f"Unsupported GPXM flags for version 2: 0x{self.flags:02X}"
            )

        if not (0 <= self.original_size <= MAX_UINT32):
            raise InvalidFormatError("Original size is out of uint32 range.")

        if not (0 <= self.compressed_size <= MAX_UINT32):
            raise InvalidFormatError("Compressed size is out of uint32 range.")

        object.__setattr__(self, "checksum", self.checksum & 0xFFFFFFFF)

    def to_binary(self) -> bytes:
        return _HEADER_STRUCT.pack(
            HEADER_MAGIC,
            self.version,
            self.flags,
            self.original_size,
            self.compressed_size,
            self.checksum,
        )

    @classmethod
    def from_binary(cls, data: bytes | bytearray | memoryview) -> Header:
        if len(data) < HEADER_SIZE:
            raise InvalidFormatError("Input is shorter than the 18-byte GPXM header.")

        magic, version, flags, original_size, compressed_size, checksum = (
            _HEADER_STRUCT.unpack_from(data, 0)
        )

        if magic != HEADER_MAGIC:
            raise InvalidFormatError("Invalid GPXM magic bytes.")

        return cls(
            original_size=original_size,
            compressed_size=compressed_size,
            checksum=checksum,
            version=version,
            flags=flags,
        )