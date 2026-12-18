<?php

declare(strict_types=1);

namespace GPXM;

use DOMDocument;
use DOMElement;
use GPXM\Exceptions\InvalidFormatException;

final class DeltaCodec
{
    private const LAT_LON_SCALE = 10000000;
    private const ELE_SCALE = 10;
    private const TEMP_SCALE = 10;

    private const TRACK_POINT_EXT_NAMESPACES = [
        'http://www.garmin.com/xmlschemas/TrackPointExtension/v1',
        'http://www.garmin.com/xmlschemas/TrackPointExtension/v2',
    ];
    private const GARMIN_POWER_NAMESPACE = 'http://www.garmin.com/xmlschemas/PowerExtension/v1';
    private const CLUETRUST_NAMESPACE = 'http://www.cluetrust.com/XML/GPXDATA/1/0';

    public function parseGpx(string $gpxXml): array
    {
        $previousErrors = libxml_use_internal_errors(true);
        $document = new DOMDocument();

        try {
            $loaded = $document->loadXML($gpxXml, LIBXML_NONET);
            if ($loaded === false || $document->documentElement === null) {
                throw new InvalidFormatException('Failed to parse GPX XML.');
            }
        } finally {
            libxml_clear_errors();
            libxml_use_internal_errors($previousErrors);
        }

        $root = $document->documentElement;
        if (($root->localName ?? '') !== 'gpx') {
            throw new InvalidFormatException('Root XML element must be <gpx>.');
        }

        $creator = $root->getAttribute('creator');
        $name = '';
        $type = '';

        foreach ($document->getElementsByTagName('*') as $element) {
            if (($element->localName ?? '') === 'trk') {
                foreach ($element->childNodes as $child) {
                    if (!$child instanceof DOMElement) {
                        continue;
                    }
                    if ($name === '' && $child->localName === 'name') {
                        $name = trim($child->textContent);
                    } elseif ($type === '' && $child->localName === 'type') {
                        $type = trim($child->textContent);
                    }
                }
                break;
            }
        }

        $points = [];
        foreach ($document->getElementsByTagName('*') as $element) {
            if (($element->localName ?? '') !== 'trkpt' && ($element->localName ?? '') !== 'rtept') {
                continue;
            }

            if (!$element->hasAttribute('lat') || !$element->hasAttribute('lon')) {
                continue;
            }

            $point = [
                'lat' => (float) $element->getAttribute('lat'),
                'lon' => (float) $element->getAttribute('lon'),
                'ele' => null,
                'time' => null,
                'hr' => null,
                'cad' => null,
                'power' => null,
                'atemp' => null,
            ];

            foreach ($element->childNodes as $child) {
                if (!$child instanceof DOMElement) {
                    continue;
                }
                if ($child->localName === 'ele') {
                    $point['ele'] = (float) trim($child->textContent);
                } elseif ($child->localName === 'time') {
                    $ts = strtotime(trim($child->textContent));
                    $point['time'] = $ts !== false ? $ts : null;
                } elseif ($child->localName === 'extensions') {
                    $this->extractSensors($child, $point);
                }
            }

            $points[] = $point;
        }

        return [
            'creator' => $creator,
            'name' => $name,
            'type' => $type,
            'points' => $points,
        ];
    }

    public function encodeTrack(array $track, bool $includeSensors = false): array
    {
        $points = $track['points'] ?? [];
        $hasEle = false;
        $hasTime = false;
        $hasSensors = false;

        foreach ($points as $point) {
            if ($point['ele'] !== null) {
                $hasEle = true;
            }
            if ($point['time'] !== null) {
                $hasTime = true;
            }
            if (
                $includeSensors && (
                    $point['hr'] !== null
                    || $point['cad'] !== null
                    || $point['power'] !== null
                    || $point['atemp'] !== null
                )
            ) {
                $hasSensors = true;
            }
        }

        $flags = Header::FLAG_DELTA;
        if ($hasEle) {
            $flags |= Header::FLAG_ELE;
        }
        if ($hasTime) {
            $flags |= Header::FLAG_TIME;
        }
        if ($hasSensors) {
            $flags |= Header::FLAG_SENSORS;
        }

        $payload = Varint::encodeString((string) ($track['creator'] ?? ''));
        $payload .= Varint::encodeString((string) ($track['name'] ?? ''));
        $payload .= Varint::encodeString((string) ($track['type'] ?? ''));
        $payload .= Varint::encodeUnsigned(count($points));

        $lats = [];
        $lons = [];
        $eles = [];
        $times = [];
        $hrs = [];
        $cads = [];
        $powers = [];
        $atemps = [];

        foreach ($points as $point) {
            $lats[] = (int) round(((float) $point['lat']) * self::LAT_LON_SCALE);
            $lons[] = (int) round(((float) $point['lon']) * self::LAT_LON_SCALE);
            $eles[] = $point['ele'] !== null ? (int) round(((float) $point['ele']) * self::ELE_SCALE) : null;
            $times[] = $point['time'] !== null ? (int) $point['time'] : null;
            $hrs[] = $point['hr'] !== null ? (int) $point['hr'] : null;
            $cads[] = $point['cad'] !== null ? (int) $point['cad'] : null;
            $powers[] = $point['power'] !== null ? (int) $point['power'] : null;
            $atemps[] = $point['atemp'] !== null ? (int) round(((float) $point['atemp']) * self::TEMP_SCALE) : null;
        }

        $payload .= $this->encodeRequiredColumn($lats);
        $payload .= $this->encodeRequiredColumn($lons);

        if ($hasEle) {
            $payload .= $this->encodeOptionalColumn($eles);
        }

        if ($hasTime) {
            $payload .= $this->encodeOptionalColumn($times);
        }

        if ($hasSensors) {
            $payload .= $this->encodeOptionalColumn($hrs);
            $payload .= $this->encodeOptionalColumn($cads);
            $payload .= $this->encodeOptionalColumn($powers);
            $payload .= $this->encodeOptionalColumn($atemps);
        }

        return [$payload, $flags];
    }

    public function decodeTrack(string $payload, int $flags): array
    {
        if (($flags & Header::FLAG_DELTA) === 0) {
            throw new InvalidFormatException('Missing delta flag in GPXM 2.0 header.');
        }

        $offset = 0;
        $creator = Varint::decodeString($payload, $offset);
        $name = Varint::decodeString($payload, $offset);
        $type = Varint::decodeString($payload, $offset);
        $count = Varint::decodeUnsigned($payload, $offset);

        $lats = $this->decodeRequiredColumn($payload, $offset, $count);
        $lons = $this->decodeRequiredColumn($payload, $offset, $count);

        $hasEle = ($flags & Header::FLAG_ELE) !== 0;
        $hasTime = ($flags & Header::FLAG_TIME) !== 0;
        $hasSensors = ($flags & Header::FLAG_SENSORS) !== 0;

        $eles = $hasEle ? $this->decodeOptionalColumn($payload, $offset, $count) : array_fill(0, $count, null);
        $times = $hasTime ? $this->decodeOptionalColumn($payload, $offset, $count) : array_fill(0, $count, null);
        $hrs = $hasSensors ? $this->decodeOptionalColumn($payload, $offset, $count) : array_fill(0, $count, null);
        $cads = $hasSensors ? $this->decodeOptionalColumn($payload, $offset, $count) : array_fill(0, $count, null);
        $powers = $hasSensors ? $this->decodeOptionalColumn($payload, $offset, $count) : array_fill(0, $count, null);
        $atemps = $hasSensors ? $this->decodeOptionalColumn($payload, $offset, $count) : array_fill(0, $count, null);

        if ($offset !== strlen($payload)) {
            throw new InvalidFormatException('Trailing bytes found in GPXM 2.0 delta payload.');
        }

        $points = [];
        for ($i = 0; $i < $count; $i++) {
            $points[] = [
                'lat' => $lats[$i] / self::LAT_LON_SCALE,
                'lon' => $lons[$i] / self::LAT_LON_SCALE,
                'ele' => $eles[$i] !== null ? $eles[$i] / self::ELE_SCALE : null,
                'time' => $times[$i],
                'hr' => $hrs[$i],
                'cad' => $cads[$i],
                'power' => $powers[$i],
                'atemp' => $atemps[$i] !== null ? $atemps[$i] / self::TEMP_SCALE : null,
            ];
        }

        return [
            'creator' => $creator,
            'name' => $name,
            'type' => $type,
            'points' => $points,
        ];
    }

    public function buildGpxXml(array $track): string
    {
        $creator = htmlspecialchars((string) ($track['creator'] !== '' ? $track['creator'] : 'GPXM 2.0'), ENT_XML1 | ENT_QUOTES, 'UTF-8');
        $name = (string) ($track['name'] ?? '');
        $type = (string) ($track['type'] ?? '');
        $points = $track['points'] ?? [];

        $hasTpx = false;
        $hasPower = false;
        foreach ($points as $point) {
            if ($point['hr'] !== null || $point['cad'] !== null || $point['atemp'] !== null) {
                $hasTpx = true;
            }
            if ($point['power'] !== null) {
                $hasPower = true;
            }
        }

        $xml = '<?xml version="1.0" encoding="UTF-8"?>' . "\n";
        $xml .= '<gpx version="1.1" creator="' . $creator . '" xmlns="http://www.topografix.com/GPX/1/1"';
        if ($hasTpx) {
            $xml .= ' xmlns:gpxtpx="http://www.garmin.com/xmlschemas/TrackPointExtension/v1"';
        }
        if ($hasPower) {
            $xml .= ' xmlns:pwr="http://www.garmin.com/xmlschemas/PowerExtension/v1"';
        }
        $xml .= ">\n  <trk>\n";

        if ($name !== '') {
            $xml .= '    <name>' . htmlspecialchars($name, ENT_XML1 | ENT_QUOTES, 'UTF-8') . "</name>\n";
        }
        if ($type !== '') {
            $xml .= '    <type>' . htmlspecialchars($type, ENT_XML1 | ENT_QUOTES, 'UTF-8') . "</type>\n";
        }

        $xml .= "    <trkseg>\n";
        foreach ($points as $point) {
            $lat = number_format((float) $point['lat'], 7, '.', '');
            $lon = number_format((float) $point['lon'], 7, '.', '');
            $xml .= '      <trkpt lat="' . $lat . '" lon="' . $lon . "\">\n";

            if ($point['ele'] !== null) {
                $xml .= '        <ele>' . number_format((float) $point['ele'], 1, '.', '') . "</ele>\n";
            }
            if ($point['time'] !== null) {
                $xml .= '        <time>' . gmdate('Y-m-d\TH:i:s\Z', (int) $point['time']) . "</time>\n";
            }

            $pointHasTpx = $point['hr'] !== null || $point['cad'] !== null || $point['atemp'] !== null;
            if ($pointHasTpx || $point['power'] !== null) {
                $xml .= "        <extensions>\n";
                if ($pointHasTpx) {
                    $xml .= "          <gpxtpx:TrackPointExtension>\n";
                    if ($point['atemp'] !== null) {
                        $xml .= '            <gpxtpx:atemp>' . number_format((float) $point['atemp'], 1, '.', '') . "</gpxtpx:atemp>\n";
                    }
                    if ($point['hr'] !== null) {
                        $xml .= '            <gpxtpx:hr>' . (int) $point['hr'] . "</gpxtpx:hr>\n";
                    }
                    if ($point['cad'] !== null) {
                        $xml .= '            <gpxtpx:cad>' . (int) $point['cad'] . "</gpxtpx:cad>\n";
                    }
                    $xml .= "          </gpxtpx:TrackPointExtension>\n";
                }
                if ($point['power'] !== null) {
                    $xml .= '          <pwr:PowerInWatts>' . (int) $point['power'] . "</pwr:PowerInWatts>\n";
                }
                $xml .= "        </extensions>\n";
            }

            $xml .= "      </trkpt>\n";
        }
        $xml .= "    </trkseg>\n  </trk>\n</gpx>\n";

        return $xml;
    }

    private function extractSensors(DOMElement $node, array &$point): void
    {
        foreach ($node->childNodes as $child) {
            if (!$child instanceof DOMElement) {
                continue;
            }
            $ns = $child->namespaceURI ?? '';
            $name = $child->localName ?? '';
            $text = trim($child->textContent);

            if (in_array($ns, self::TRACK_POINT_EXT_NAMESPACES, true)) {
                if ($name === 'hr' && $text !== '') {
                    $point['hr'] = (int) $text;
                } elseif ($name === 'cad' && $text !== '') {
                    $point['cad'] = (int) $text;
                } elseif ($name === 'atemp' && $text !== '') {
                    $point['atemp'] = (float) $text;
                }
            } elseif ($ns === self::GARMIN_POWER_NAMESPACE && $name === 'PowerInWatts' && $text !== '') {
                $point['power'] = (int) $text;
            } elseif ($ns === self::CLUETRUST_NAMESPACE) {
                if ($name === 'hr' && $text !== '') {
                    $point['hr'] = (int) $text;
                } elseif ($name === 'cadence' && $text !== '') {
                    $point['cad'] = (int) $text;
                } elseif ($name === 'temp' && $text !== '') {
                    $point['atemp'] = (float) $text;
                }
            } elseif ($name === 'power' && $text !== '') {
                $point['power'] = (int) $text;
            }

            if ($child->hasChildNodes()) {
                $this->extractSensors($child, $point);
            }
        }
    }

    private function encodeRequiredColumn(array $values): string
    {
        $out = '';
        $prev = 0;
        foreach ($values as $value) {
            $out .= Varint::encodeSigned($value - $prev);
            $prev = $value;
        }
        return $out;
    }

    private function decodeRequiredColumn(string $data, int &$offset, int $count): array
    {
        $values = [];
        $prev = 0;
        for ($i = 0; $i < $count; $i++) {
            $current = $prev + Varint::decodeSigned($data, $offset);
            $values[] = $current;
            $prev = $current;
        }
        return $values;
    }

    private function encodeOptionalColumn(array $values): string
    {
        $out = '';
        $bitmapLength = intdiv(count($values) + 7, 8);
        $bitmap = array_fill(0, $bitmapLength, 0);

        foreach ($values as $index => $value) {
            if ($value !== null) {
                $bitmap[intdiv($index, 8)] |= (1 << ($index % 8));
            }
        }

        foreach ($bitmap as $byte) {
            $out .= chr($byte);
        }

        $prev = 0;
        foreach ($values as $value) {
            if ($value === null) {
                continue;
            }
            $out .= Varint::encodeSigned($value - $prev);
            $prev = $value;
        }

        return $out;
    }

    private function decodeOptionalColumn(string $data, int &$offset, int $count): array
    {
        $bitmapLength = intdiv($count + 7, 8);
        if ($offset + $bitmapLength > strlen($data)) {
            throw new InvalidFormatException('Unexpected end of column bitmap.');
        }

        $bitmap = substr($data, $offset, $bitmapLength);
        $offset += $bitmapLength;

        $values = [];
        $prev = 0;
        for ($i = 0; $i < $count; $i++) {
            $present = (ord($bitmap[intdiv($i, 8)]) & (1 << ($i % 8))) !== 0;
            if (!$present) {
                $values[] = null;
                continue;
            }
            $current = $prev + Varint::decodeSigned($data, $offset);
            $values[] = $current;
            $prev = $current;
        }

        return $values;
    }
}