<?php

declare(strict_types=1);

namespace GPXM;

use GPXM\Exceptions\IOException;

final class GPXM
{
    private Encoder $encoder;
    private Decoder $decoder;

    public function __construct(?Encoder $encoder = null, ?Decoder $decoder = null)
    {
        $this->encoder = $encoder ?? new Encoder();
        $this->decoder = $decoder ?? new Decoder();
    }

    public function encode(string $gpxData, int $level = Encoder::DEFAULT_LEVEL, ?Options $options = null): string
    {
        return $this->encoder->encode($gpxData, $level, $options);
    }

    public function decode(string $gpxmData): string
    {
        return $this->decoder->decode($gpxmData);
    }

    public function inspect(string $gpxmData): Header
    {
        return $this->decoder->inspect($gpxmData);
    }

    public function encodeFile(
        string $inputPath,
        string $outputPath,
        int $level = Encoder::DEFAULT_LEVEL,
        ?Options $options = null
    ): Header {
        $data = $this->readFile($inputPath);
        $encoded = $this->encoder->encode($data, $level, $options);
        $this->writeFile($outputPath, $encoded);

        return Header::fromBinary($encoded);
    }

    public function decodeFile(string $inputPath, string $outputPath): Header
    {
        $data = $this->readFile($inputPath);
        $header = Header::fromBinary($data);
        $decoded = $this->decoder->decode($data);
        $this->writeFile($outputPath, $decoded);

        return $header;
    }

    public function inspectFile(string $inputPath): Header
    {
        $handle = @fopen($inputPath, 'rb');
        if ($handle === false) {
            throw new IOException(sprintf('Unable to open file for reading: %s', $inputPath));
        }

        try {
            $bytes = fread($handle, Header::SIZE);
        } finally {
            fclose($handle);
        }

        if ($bytes === false) {
            throw new IOException(sprintf('Unable to read header from file: %s', $inputPath));
        }

        return Header::fromBinary($bytes);
    }

    private function readFile(string $path): string
    {
        if (!is_file($path) || !is_readable($path)) {
            throw new IOException(sprintf('File does not exist or is not readable: %s', $path));
        }

        $content = @file_get_contents($path);
        if ($content === false) {
            throw new IOException(sprintf('Failed to read file: %s', $path));
        }

        return $content;
    }

    private function writeFile(string $path, string $content): void
    {
        $written = @file_put_contents($path, $content, LOCK_EX);
        if ($written === false || $written !== strlen($content)) {
            throw new IOException(sprintf('Failed to write file: %s', $path));
        }
    }
}