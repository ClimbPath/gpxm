<?php

declare(strict_types=1);

namespace GPXM;

use GPXM\Exceptions\InvalidFormatException;

final class Varint
{
    public static function encodeZigZag(int $value): int
    {
        return ($value << 1) ^ ($value >> 63);
    }

    public static function decodeZigZag(int $value): int
    {
        return ($value >> 1) ^ -($value & 1);
    }

    public static function encodeUnsigned(int $value): string
    {
        if ($value < 0) {
            throw new InvalidFormatException('Unsigned varint value cannot be negative.');
        }

        $out = '';
        while ($value >= 0x80) {
            $out .= chr(($value & 0x7F) | 0x80);
            $value >>= 7;
        }

        return $out . chr($value);
    }

    public static function decodeUnsigned(string $data, int &$offset): int
    {
        $length = strlen($data);
        $result = 0;
        $shift = 0;

        while (true) {
            if ($offset >= $length) {
                throw new InvalidFormatException('Unexpected end of varint stream.');
            }

            $byte = ord($data[$offset]);
            $offset++;

            if ($shift > 56) {
                throw new InvalidFormatException('Varint value overflows 64-bit integer.');
            }

            $result |= ($byte & 0x7F) << $shift;

            if (($byte & 0x80) === 0) {
                return $result;
            }

            $shift += 7;
        }
    }

    public static function encodeSigned(int $value): string
    {
        return self::encodeUnsigned(self::encodeZigZag($value));
    }

    public static function decodeSigned(string $data, int &$offset): int
    {
        return self::decodeZigZag(self::decodeUnsigned($data, $offset));
    }

    public static function encodeString(string $value): string
    {
        return self::encodeUnsigned(strlen($value)) . $value;
    }

    public static function decodeString(string $data, int &$offset): string
    {
        $byteLength = self::decodeUnsigned($data, $offset);
        if ($byteLength < 0 || $offset + $byteLength > strlen($data)) {
            throw new InvalidFormatException('Unexpected end of string in delta payload.');
        }

        $value = substr($data, $offset, $byteLength);
        $offset += $byteLength;

        return $value;
    }
}