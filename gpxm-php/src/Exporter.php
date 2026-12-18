<?php

declare(strict_types=1);

namespace GPXM;

final class Exporter
{
    public function toGeoJson(array $track): string
    {
        $points = $track['points'] ?? [];
        $coordinates = [];

        foreach ($points as $point) {
            $coord = [(float) $point['lon'], (float) $point['lat']];
            if ($point['ele'] !== null) {
                $coord[] = (float) $point['ele'];
            }
            $coordinates[] = $coord;
        }

        $featureCollection = [
            'type' => 'FeatureCollection',
            'features' => [
                [
                    'type' => 'Feature',
                    'properties' => [
                        'name' => (string) ($track['name'] ?? ''),
                        'type' => (string) ($track['type'] ?? ''),
                        'creator' => (string) ($track['creator'] ?? ''),
                        'points' => count($points),
                    ],
                    'geometry' => [
                        'type' => 'LineString',
                        'coordinates' => $coordinates,
                    ],
                ],
            ],
        ];

        return (string) json_encode($featureCollection, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
    }

    public function toPolyline(array $track): string
    {
        $points = $track['points'] ?? [];
        $encoded = '';
        $prevLat = 0;
        $prevLon = 0;

        foreach ($points as $point) {
            $lat = (int) round(((float) $point['lat']) * 100000);
            $lon = (int) round(((float) $point['lon']) * 100000);

            $encoded .= $this->encodePolylineValue($lat - $prevLat);
            $encoded .= $this->encodePolylineValue($lon - $prevLon);

            $prevLat = $lat;
            $prevLon = $lon;
        }

        return $encoded;
    }

    public function toCsv(array $track): string
    {
        $lines = ["lat,lon,ele,time,hr,cad,power,atemp"];
        foreach ($track['points'] ?? [] as $point) {
            $lines[] = implode(',', [
                number_format((float) $point['lat'], 7, '.', ''),
                number_format((float) $point['lon'], 7, '.', ''),
                $point['ele'] !== null ? number_format((float) $point['ele'], 1, '.', '') : '',
                $point['time'] !== null ? gmdate('Y-m-d\TH:i:s\Z', (int) $point['time']) : '',
                $point['hr'] !== null ? (string) (int) $point['hr'] : '',
                $point['cad'] !== null ? (string) (int) $point['cad'] : '',
                $point['power'] !== null ? (string) (int) $point['power'] : '',
                $point['atemp'] !== null ? number_format((float) $point['atemp'], 1, '.', '') : '',
            ]);
        }

        return implode("\n", $lines) . "\n";
    }

    private function encodePolylineValue(int $value): string
    {
        $v = $value < 0 ? ~($value << 1) : ($value << 1);
        $out = '';

        while ($v >= 0x20) {
            $out .= chr((0x20 | ($v & 0x1F)) + 63);
            $v >>= 5;
        }

        return $out . chr($v + 63);
    }
}