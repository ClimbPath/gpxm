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
        $this->cleaner =$cleaner ?? new Cleaner();
        $this->deltaCodec =$deltaCodec ?? new DeltaCodec();
    }

    public function encode(string $gpxData, int $level = self::DEFAULT_LEVEL, ?Options $options = null): string
    {
        $this->assertValidLevel($level);
        $opts =$options ?? Options::preserve();
        $payload =$opts->shouldClean() ? $this->cleaner->clean($gpxData, $opts) :$gpxData;
        return $this->compressAndPack($payload,$level, Header::VERSION_1, Header::DEFAULT_FLAGS);
    }

    public function encodeV2(
        string $gpxData,
        int $level = self::DEFAULT_LEVEL,
        bool|Options $options = false
    ): string {
        $this->assertValidLevel($level);
        $opts =$options instanceof Options
            ? $options
            : new Options(includeEle: true, includeTime: true, includeSensors: $options);

        $track = $this->deltaCodec->parseGpx($gpxData);
        [$payload, $flags] =$this->deltaCodec->encodeTrack($track,$opts);
        return $this->compressAndPack($payload, $level, Header::VERSION_2,$flags);
    }

    private function compressAndPack(string $payload, int$level, int $version, int$flags): string
    {
        $originalSize = strlen($payload);$compressed = gzdeflate($payload,$level);
        if ($compressed === false) {
            throw new CompressionException('Failed to deflate GPXM payload.');
        }
        $checksum = Checksum::crc32($payload);
        $header = new Header($originalSize, strlen($compressed),$checksum, $version,$flags);
        return $header->toBinary() .$compressed;
    }

    private function assertValidLevel(int $level): void
    {
        if ($level < 0 || $level > 9) {
            throw new InvalidFormatException('Compression level must be between 0 and 9.');
        }
    }
}