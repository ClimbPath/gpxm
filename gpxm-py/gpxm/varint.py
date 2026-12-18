from __future__ import annotations

from .exceptions import InvalidFormatError


def encode_zigzag(value: int) -> int:
    return (value << 1) ^ (value >> 63)


def decode_zigzag(value: int) -> int:
    return (value >> 1) ^ -(value & 1)


def encode_unsigned(value: int, target: bytearray) -> None:
    if value < 0:
        raise InvalidFormatError("Unsigned varint value cannot be negative.")

    while value >= 0x80:
        target.append((value & 0x7F) | 0x80)
        value >>= 7

    target.append(value)


def decode_unsigned(data: bytes | bytearray | memoryview, state: list[int]) -> int:
    length = len(data)
    result = 0
    shift = 0

    while True:
        offset = state[0]
        if offset >= length:
            raise InvalidFormatError("Unexpected end of varint stream.")

        byte = data[offset]
        state[0] = offset + 1

        if shift > 56:
            raise InvalidFormatError("Varint value overflows 64-bit integer.")

        result |= (byte & 0x7F) << shift

        if (byte & 0x80) == 0:
            return result

        shift += 7


def encode_signed(value: int, target: bytearray) -> None:
    encode_unsigned(encode_zigzag(value), target)


def decode_signed(data: bytes | bytearray | memoryview, state: list[int]) -> int:
    return decode_zigzag(decode_unsigned(data, state))


def encode_string(value: str, target: bytearray) -> None:
    encoded = value.encode("utf-8")
    encode_unsigned(len(encoded), target)
    target.extend(encoded)


def decode_string(data: bytes | bytearray | memoryview, state: list[int]) -> str:
    byte_length = decode_unsigned(data, state)
    offset = state[0]
    if byte_length < 0 or offset + byte_length > len(data):
        raise InvalidFormatError("Unexpected end of string in delta payload.")

    raw = bytes(data[offset : offset + byte_length])
    state[0] = offset + byte_length

    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError as exc:
        raise InvalidFormatError("Invalid UTF-8 string in delta payload.") from exc