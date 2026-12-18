<?php

declare(strict_types=1);

namespace GPXM;

use GPXM\Exceptions\IOException;
use GPXM\Exceptions\InvalidFormatException;

final class GPXM
{
    private Encoder $encoder;
    private Decoder $decoder;
    private Exporter $exporter;

    public function __construct(?Encoder $encoder = null, ?Decoder $decoder = null, ?Exporter $exporter = null)
    {
        $this->encoder = $encoder ?? new Encoder();
        $this->decoder = $decoder ?? new Decoder();
        $this->exporter = $exporter ?? new Exporter();
    }

    public function encode(string $gpxData, int $level = Encoder::DEFAULT_LEVEL, ?Options $options = null): string
    {
        return $this->encoder->encode($gpxData, $level, $options);
    }

    public function encodeV2(string $gpxData, int $level = Encoder::DEFAULT_LEVEL, bool $includeSensors = false): string
    {
        return $this->encoder->encodeV2($gpxData, $level, $includeSensors);
    }

    public function decode(string $gpxmData): string
    {
        return $this->decoder->decode($gpxmData);
    }

    public function inspect(string $gpxmData): Header
    {
        return $this->decoder->inspect($gpxmData);
    }

    public function verify(string $gpxmData): Header
    {
        [$header] = $this->decoder->decodeRaw($gpxmData);
        return $header;
    }

    public function upgrade(string $gpxmV1Data, int $level = Encoder::DEFAULT_LEVEL, bool $includeSensors = false): string
    {
        [$header, $payload] = $this->decoder->decodeRaw($gpxmV1Data);
        if ($header->version === Header::VERSION_2) {
            return $gpxmV1Data;
        }
        return $this->encoder->encodeV2($payload, $level, $includeSensors);
    }

    public function toGeoJson(string $gpxmData): string
    {
        return $this->exporter->toGeoJson($this->decoder->decodeTrack($gpxmData));
    }

    public function toPolyline(string $gpxmData): string
    {
        return $this->exporter->toPolyline($this->decoder->decodeTrack($gpxmData));
    }

    public function toCsv(string $gpxmData): string
    {
        return $this->exporter->toCsv($this->decoder->decodeTrack($gpxmData));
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

    public function encodeV2File(
        string $inputPath,
        string $outputPath,
        int $level = Encoder::DEFAULT_LEVEL,
        bool $includeSensors = false
    ): Header {
        $data = $this->readFile($inputPath);
        $encoded = $this->encoder->encodeV2($data, $level, $includeSensors);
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

    public function upgradeFile(
        string $inputPath,
        string $outputPath,
        int $level = Encoder::DEFAULT_LEVEL,
        bool $includeSensors = false
    ): Header {
        $data = $this->readFile($inputPath);
        $upgraded = $this->upgrade($data, $level, $includeSensors);
        $this->writeFile($outputPath, $upgraded);

        return Header::fromBinary($upgraded);
    }

    public function verifyFile(string $inputPath): Header
    {
        return $this->verify($this->readFile($inputPath));
    }

    public function exportFile(string $format, string $inputPath, string $outputPath): void
    {
        $data = $this->readFile($inputPath);
        $content = match (strtolower($format)) {
            'geojson' => $this->toGeoJson($data),
            'polyline' => $this->toPolyline($data),
            'csv' => $this->toCsv($data),
            default => throw new InvalidFormatException(sprintf('Unsupported export format: %s', $format)),
        };
        $this->writeFile($outputPath, $content);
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