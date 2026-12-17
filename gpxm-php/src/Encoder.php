<?php

declare(strict_types=1);

namespace GPXM;

use GPXM\Exceptions\CompressionException;
use GPXM\Exceptions\InvalidFormatException;

final class Encoder
{
    public const DEFAULT_LEVEL = 6;

    public function encode(string $gpxData, int $level = self::DEFAULT_LEVEL): string
    {
        if ($level < 0 || $level > 9) {
            throw new InvalidFormatException('Compression level must be between 0 and 9.');
        }

        $originalSize = strlen($gpxData);
        if ($originalSize > Header::MAX_UINT32) {
            throw new InvalidFormatException('Input GPX data exceeds maximum supported size.');
        }

        $compressed = @gzdeflate($gpxData, $level);
        if ($compressed === false) {
            throw new CompressionException('Failed to deflate GPX data.');
        }

        $compressedSize = strlen($compressed);
        $checksum = Checksum::crc32($gpxData);
        $header = new Header($originalSize, $compressedSize, $checksum);

        return $header->toBinary() . $compressed;
    }
}