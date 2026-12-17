<?php

declare(strict_types=1);

namespace GPXM;

use GPXM\Exceptions\InvalidFormatException;

final class Header
{
    public const MAGIC = 'GPXM';
    public const VERSION = 1;
    public const FLAGS = 0;
    public const SIZE = 18;
    public const MAX_UINT32 = 4294967295;

    public readonly int $version;
    public readonly int $flags;
    public readonly int $originalSize;
    public readonly int $compressedSize;
    public readonly int $checksum;

    public function __construct(
        int $originalSize,
        int $compressedSize,
        int $checksum,
        int $version = self::VERSION,
        int $flags = self::FLAGS
    ) {
        if ($originalSize < 0 || $originalSize > self::MAX_UINT32) {
            throw new InvalidFormatException('Original size exceeds uint32 range.');
        }

        if ($compressedSize < 0 || $compressedSize > self::MAX_UINT32) {
            throw new InvalidFormatException('Compressed size exceeds uint32 range.');
        }

        $this->version = $version;
        $this->flags = $flags;
        $this->originalSize = $originalSize;
        $this->compressedSize = $compressedSize;
        $this->checksum = $checksum & 0xFFFFFFFF;
    }

    public function toBinary(): string
    {
        return self::MAGIC . pack(
            'CCNNN',
            $this->version,
            $this->flags,
            $this->originalSize,
            $this->compressedSize,
            $this->checksum
        );
    }

    public static function fromBinary(string $bytes): self
    {
        if (strlen($bytes) < self::SIZE) {
            throw new InvalidFormatException('Input is shorter than the 18-byte GPXM header.');
        }

        if (substr($bytes, 0, 4) !== self::MAGIC) {
            throw new InvalidFormatException('Invalid GPXM magic bytes.');
        }

        $unpacked = unpack('Cversion/Cflags/NoriginalSize/NcompressedSize/Nchecksum', substr($bytes, 4, 14));
        if ($unpacked === false) {
            throw new InvalidFormatException('Failed to unpack GPXM header.');
        }

        if ($unpacked['version'] !== self::VERSION) {
            throw new InvalidFormatException(
                sprintf('Unsupported GPXM version: %d.', $unpacked['version'])
            );
        }

        if ($unpacked['flags'] !== self::FLAGS) {
            throw new InvalidFormatException(
                sprintf('Unsupported GPXM flags: %d.', $unpacked['flags'])
            );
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