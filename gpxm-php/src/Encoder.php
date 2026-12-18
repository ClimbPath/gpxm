<?php

declare(strict_types=1);

namespace GPXM;

use GPXM\Exceptions\CompressionException;
use GPXM\Exceptions\InvalidFormatException;

final class Encoder
{
    public const DEFAULT_LEVEL = 6;

    private Cleaner $cleaner;
    private DeltaCodec $deltaCodec;

    public function __construct(?Cleaner $cleaner = null, ?DeltaCodec $deltaCodec = null)
    {
        $this->cleaner = $cleaner ?? new Cleaner();
        $this->deltaCodec = $deltaCodec ?? new DeltaCodec();
    }

    public function encode(string $gpxData, int $level = self::DEFAULT_LEVEL, ?Options $options = null): string
    {
        $this->assertValidLevel($level);

        $payloadInput = $options !== null && $options->shouldClean()
            ? $this->cleaner->clean($gpxData, $options)
            : $gpxData;

        return $this->compressAndPack($payloadInput, $level, Header::VERSION_1, Header::FLAGS);
    }

    public function encodeV2(string $gpxData, int $level = self::DEFAULT_LEVEL, bool $includeSensors = false): string
    {
        $this->assertValidLevel($level);

        $track = $this->deltaCodec->parseGpx($gpxData);
        [$deltaPayload, $flags] = $this->deltaCodec->encodeTrack($track, $includeSensors);

        return $this->compressAndPack($deltaPayload, $level, Header::VERSION_2, $flags);
    }

    private function compressAndPack(string $payloadInput, int $level, int $version, int $flags): string
    {
        $originalSize = strlen($payloadInput);
        if ($originalSize > Header::MAX_UINT32) {
            throw new InvalidFormatException('Input data exceeds maximum supported size.');
        }

        $compressed = @gzdeflate($payloadInput, $level);
        if ($compressed === false) {
            throw new CompressionException('Failed to deflate payload data.');
        }

        $compressedSize = strlen($compressed);
        if ($compressedSize > Header::MAX_UINT32) {
            throw new InvalidFormatException('Compressed payload exceeds maximum supported size.');
        }

        $checksum = Checksum::crc32($payloadInput);
        $header = new Header($originalSize, $compressedSize, $checksum, $version, $flags);

        return $header->toBinary() . $compressed;
    }

    private function assertValidLevel(int $level): void
    {
        if ($level < 0 || $level > 9) {
            throw new InvalidFormatException('Compression level must be between 0 and 9.');
        }
    }
}