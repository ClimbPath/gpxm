<?php

declare(strict_types=1);

namespace GPXM;

final class Checksum
{
    public static function crc32(string $data): int
    {
        return crc32($data) & 0xFFFFFFFF;
    }

    public static function verify(string $data, int $expected): bool
    {
        return self::crc32($data) === ($expected & 0xFFFFFFFF);
    }
}