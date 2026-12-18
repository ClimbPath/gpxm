<?php

declare(strict_types=1);

namespace GPXM;

use GPXM\Exceptions\InvalidFormatException;

final class Header
{
    public const MAGIC = 'GPXM';
    public const VERSION_1 = 0x01;
    public const VERSION_2 = 0x02;
    public const VERSION = self::VERSION_1;
    public const FLAGS = 0x00;
    public const FLAG_DELTA = 0x01;
    public const FLAG_ELE = 0x02;
    public const FLAG_TIME = 0x04;
    public const FLAG_SENSORS = 0x08;
    public const SIZE = 18;
    public const MAX_UINT32 = 4294967295;

    public readonly int $originalSize;
    public readonly int $compressedSize;
    public readonly int $checksum;
    public readonly int $version;
    public readonly int $flags;

    public function __construct(
        int $originalSize,
        int $compressedSize,
        int $checksum,
        int $version = self::VERSION_1,
        int $flags = self::FLAGS
    ) {
        if ($version !== self::VERSION_1 && $version !== self::VERSION_2) {
            throw new InvalidFormatException(sprintf('Unsupported GPXM version: %d', $version));
        }

        if ($version === self::VERSION_1 && $flags !== 0) {
            throw new InvalidFormatException(sprintf('Unsupported GPXM flags for version 1: 0x%02X', $flags));
        }

        if ($version === self::VERSION_2 && ($flags & ~0x0F) !== 0) {
            throw new InvalidFormatException(sprintf('Unsupported GPXM flags for version 2: 0x%02X', $flags));
        }

        if ($originalSize < 0 || $originalSize > self::MAX_UINT32) {
            throw new InvalidFormatException('Original size is out of uint32 range.');
        }

        if ($compressedSize < 0 || $compressedSize > self::MAX_UINT32) {
            throw new InvalidFormatException('Compressed size is out of uint32 range.');
        }

        $this->originalSize = $originalSize;
        $this->compressedSize = $compressedSize;
        $this->checksum = $checksum & 0xFFFFFFFF;
        $this->version = $version;
        $this->flags = $flags;
    }

    public function toBinary(): string
    {
        return pack(
            'a4CCNNN',
            self::MAGIC,
            $this->version,
            $this->flags,
            $this->originalSize,
            $this->compressedSize,
            $this->checksum
        );
    }

    public static function fromBinary(string $data): self
    {
        if (strlen($data) < self::SIZE) {
            throw new InvalidFormatException('Input is shorter than the 18-byte GPXM header.');
        }

        $unpacked = unpack('a4magic/Cversion/Cflags/NoriginalSize/NcompressedSize/Nchecksum', substr($data, 0, self::SIZE));
        if ($unpacked === false) {
            throw new InvalidFormatException('Failed to unpack GPXM header.');
        }

        if ($unpacked['magic'] !== self::MAGIC) {
            throw new InvalidFormatException('Invalid GPXM magic bytes.');
        }

        return new self(
            (int) $unpacked['originalSize'],
            (int) $unpacked['compressedSize'],
            (int) $unpacked['checksum'],
            (int) $unpacked['version'],
            (int) $unpacked['flags']
        );
    }
}