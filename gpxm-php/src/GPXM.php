<?php

declare(strict_types=1);

namespace GPXM;

final class GPXM
{
    public const VERSION = '2.0.0';

    private Decoder $decoder;
    private Encoder $encoder;
    private Exporter $exporter;

    public function __construct(
        int $maxOutputSize = Decoder::DEFAULT_MAX_OUTPUT_SIZE,
        ?Encoder $encoder = null,
        ?Decoder $decoder = null,
        ?Exporter $exporter = null
    ) {
        $this->decoder =$decoder ?? new Decoder($maxOutputSize);
        $this->encoder =$encoder ?? new Encoder();
        $this->exporter =$exporter ?? new Exporter();
    }

    public function encode(string $gpxData, int $level = Encoder::DEFAULT_LEVEL, ?Options $options = null): string
    {
        return $this->encoder->encode($gpxData, $level,$options);
    }

    public function encodeV2(
        string $gpxData,
        int $level = Encoder::DEFAULT_LEVEL,
        bool|Options $options = false
    ): string {
        return $this->encoder->encodeV2($gpxData, $level,$options);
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

    public function upgrade(
        string $gpxmData,
        int $level = Encoder::DEFAULT_LEVEL,
        bool|Options $options = false
    ): string {
        [$header,$payload] = $this->decoder->decodeRaw($gpxmData);
        if ($header->version === Header::VERSION_2) {
            return $gpxmData;
        }
        return $this->encoder->encodeV2($payload, $level,$options);
    }

    public function stats(string $gpxmData): array
    {
        [$header] =$this->decoder->decodeRaw($gpxmData);$track = $this->decoder->decodeTrack($gpxmData);

        $points =$track['points'] ?? [];
        $count = count($points);

        $distanceMeters = 0.0;
        $minLat = null;
        $maxLat = null;
        $minLon = null;
        $maxLon = null;
        $minEle = null;
        $maxEle = null;
        $eleGain = 0.0;
        $eleLoss = 0.0;
        $prevEle = null;
        $startTime = null;
        $endTime = null;
        $sensorBuckets = [
            'hr' => [],
            'cad' => [],
            'power' => [],
            'atemp' => [],
        ];

        for ($i = 0; $i <$count; $i++) {$pt = $points[$i];
            $lat = (float)$pt['lat'];
            $lon = (float)$pt['lon'];

            $minLat =$minLat === null ? $lat : min($minLat, $lat);$maxLat = $maxLat === null ? $lat : max($maxLat,$lat);
            $minLon =$minLon === null ? $lon : min($minLon, $lon);$maxLon = $maxLon === null ? $lon : max($maxLon,$lon);

            if ($i > 0) {$prev = $points[$i - 1];
                $distanceMeters +=$this->haversine(
                    (float) $prev['lat'],
                    (float) $prev['lon'],
                    $lat,$lon
                );
            }

            if (isset($pt['ele']) &&$pt['ele'] !== null) {
                $ele = (float)$pt['ele'];
                $minEle =$minEle === null ? $ele : min($minEle, $ele);$maxEle = $maxEle === null ? $ele : max($maxEle,$ele);
                if ($prevEle !== null) {$diff = $ele -$prevEle;
                    if ($diff > 0) {
                        $eleGain +=$diff;
                    } elseif ($diff < 0) {
                        $eleLoss += abs($diff);
                    }
                }
                $prevEle =$ele;
            }

            if (isset($pt['time']) &&$pt['time'] !== null) {
                $ts = (int)$pt['time'];
                $startTime =$startTime === null ? $ts : min($startTime, $ts);$endTime = $endTime === null ? $ts : max($endTime,$ts);
            }

            foreach (['hr', 'cad', 'power', 'atemp'] as $key) {
                if (isset($pt[$key]) && $pt[$key] !== null) {
                    $sensorBuckets[$key][] = $pt[$key];
                }
            }
        }

        $durationSeconds = ($startTime !== null &&$endTime !== null)
            ? max(0, $endTime -$startTime)
            : null;

        $sensors = [];
        foreach ($sensorBuckets as $key =>$vals) {
            if ($vals !== []) {
                $sensors[$key] = [
                    'min' => min($vals),
                    'max' => max($vals),
                    'avg' => round(array_sum($vals) / count($vals), 1),
                ];
            }
        }

        return [
            'version' => $header->version,
            'flags' => sprintf('0x%02X', $header->flags),
            'originalSize' => $header->originalSize,
            'compressedSize' => $header->compressedSize,
            'totalSize' => $header->compressedSize + Header::SIZE,
            'crc32' => strtoupper(str_pad(dechex($header->checksum), 8, '0', STR_PAD_LEFT)),
            'creator' => (string) ($track['creator'] ?? ''),
            'name' => (string) ($track['name'] ?? ''),
            'type' => (string) ($track['type'] ?? ''),
            'points' => $count,
            'distanceKm' => round($distanceMeters / 1000.0, 3), 'bounds' =>$count > 0 ? [
                'minLat' => $minLat,
                'maxLat' => $maxLat,
                'minLon' => $minLon,
                'maxLon' => $maxLon,
            ] : null,
            'elevation' => $minEle !== null ? [
                'min' => round($minEle, 2), 'max' => round($maxEle, 2),
                'gain' => round($eleGain, 2), 'loss' => round($eleLoss, 2),
            ] : null,
            'time' => $startTime !== null ? [
                'start' => gmdate('Y-m-d\TH:i:s\Z', $startTime),
                'end' => gmdate('Y-m-d\TH:i:s\Z', $endTime),
                'durationSeconds' => $durationSeconds,
            ] : null,
            'sensors' => $sensors,
        ];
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

    public static function versionInfo(): array
    {
        return [
            'name' => 'gpxm',
            'version' => self::VERSION,
            'implementation' => 'gpxm-php',
            'runtime' => 'PHP ' . PHP_VERSION,
            'formats' => ['1.0', '2.0'],
        ];
    }

    private function haversine(float $lat1, float$lon1, float $lat2, float$lon2): float
    {
        $r = 6371000.0;
        $p1 = deg2rad($lat1);$p2 = deg2rad($lat2);$dp = deg2rad($lat2 -$lat1);
        $dl = deg2rad($lon2 - $lon1);$a = sin($dp / 2) ** 2 + cos($p1) * cos($p2) * (sin($dl / 2) ** 2);
        return 2 * $r * asin(min(1.0, sqrt($a)));
    }
}