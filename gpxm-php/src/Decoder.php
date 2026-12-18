<?php

declare(strict_types=1);

namespace GPXM;

use GPXM\Exceptions\CompressionException;
use GPXM\Exceptions\InvalidFormatException;

final class Decoder
{
    public const DEFAULT_MAX_OUTPUT_SIZE = 67108864;

    private int $maxOutputSize;
    private DeltaCodec $deltaCodec;

    public function __construct(int $maxOutputSize = self::DEFAULT_MAX_OUTPUT_SIZE, ?DeltaCodec $deltaCodec = null)
    {
        $this->maxOutputSize = $maxOutputSize;
        $this->deltaCodec = $deltaCodec ?? new DeltaCodec();
    }

    public function inspect(string $gpxmData): Header
    {
        return Header::fromBinary($gpxmData);
    }

    public function decodeRaw(string $gpxmData): array
    {
        $header = Header::fromBinary($gpxmData);

        if ($header->originalSize > $this->maxOutputSize) {
            throw new InvalidFormatException('Declared original size exceeds configured maximum output limit.');
        }

        $actualPayloadSize = strlen($gpxmData) - Header::SIZE;
        if ($actualPayloadSize !== $header->compressedSize) {
            throw new InvalidFormatException('Payload length does not match header compressed size.');
        }

        $payload = substr($gpxmData, Header::SIZE, $header->compressedSize);
        $decompressed = @gzinflate($payload, $header->originalSize);
        if ($decompressed === false) {
            throw new CompressionException('Failed to inflate GPXM payload.');
        }

        if (strlen($decompressed) !== $header->originalSize) {
            throw new InvalidFormatException('Decompressed size does not match header original size.');
        }

        if (Checksum::crc32($decompressed) !== $header->checksum) {
            throw new InvalidFormatException('CRC-32 checksum mismatch.');
        }

        return [$header, $decompressed];
    }

    public function decode(string $gpxmData): string
    {
        [$header, $payload] = $this->decodeRaw($gpxmData);

        if ($header->version === Header::VERSION_1) {
            return $payload;
        }

        $track = $this->deltaCodec->decodeTrack($payload, $header->flags);
        return $this->deltaCodec->buildGpxXml($track);
    }

    public function decodeTrack(string $gpxmData): array
    {
        [$header, $payload] = $this->decodeRaw($gpxmData);

        if ($header->version === Header::VERSION_2) {
            return $this->deltaCodec->decodeTrack($payload, $header->flags);
        }

        return $this->deltaCodec->parseGpx($payload);
    }
}