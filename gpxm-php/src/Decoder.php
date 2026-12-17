<?php

declare(strict_types=1);

namespace GPXM;

use GPXM\Exceptions\CompressionException;
use GPXM\Exceptions\InvalidFormatException;

final class Decoder
{
    public function decode(string $gpxmData): string
    {
        $header = Header::fromBinary($gpxmData);
        $payload = substr($gpxmData, Header::SIZE);

        if (strlen($payload) !== $header->compressedSize) {
            throw new InvalidFormatException('Payload length does not match header compressed size.');
        }

        $decompressed = @gzinflate($payload);
        if ($decompressed === false) {
            throw new CompressionException('Failed to inflate GPXM payload.');
        }

        if (strlen($decompressed) !== $header->originalSize) {
            throw new InvalidFormatException('Decompressed length does not match header original size.');
        }

        if (!Checksum::verify($decompressed, $header->checksum)) {
            throw new InvalidFormatException('Checksum verification failed.');
        }

        return $decompressed;
    }

    public function inspect(string $gpxmData): Header
    {
        return Header::fromBinary($gpxmData);
    }
}