<?php

declare(strict_types=1);

namespace Gpxm;

final class DeltaCodec
{
    private const COORD_SCALE = 10000000;
    private const ELE_SCALE = 100;

    public static function encodeTrack(array $track, bool|Options $options = false): array
    {
        $opts = $options instanceof Options
            ? $options
            : new Options(includeEle: true, includeTime: true, includeSensors: $options);

        $lats = $track['lat'] ?? [];
        $lons = $track['lon'] ?? [];
        $eles = $track['ele'] ?? [];
        $times = $track['time'] ?? [];
        $hrs = $track['hr'] ?? [];
        $cads = $track['cad'] ?? [];
        $powers = $track['power'] ?? [];
        $atemps = $track['atemp'] ?? [];

        $count = count($lats);
        $hasEle = $opts->includeEle && self::hasAnyValue($eles);
        $hasTime = $opts->includeTime && self::hasAnyValue($times);

        $keepHr = $opts->includeSensors && !$opts->stripExtensions && !$opts->removeHeartRate;
        $keepCad = $opts->includeSensors && !$opts->stripExtensions && !$opts->removeCadence;
        $keepPower = $opts->includeSensors && !$opts->stripExtensions && !$opts->removePower;
        $keepAtemp = $opts->includeSensors && !$opts->stripExtensions && !$opts->removeTemperature;

        $hasHr = $keepHr && self::hasAnyValue($hrs);
        $hasCad = $keepCad && self::hasAnyValue($cads);
        $hasPower = $keepPower && self::hasAnyValue($powers);
        $hasAtemp = $keepAtemp && self::hasAnyValue($atemps);
        $hasSensors = $hasHr || $hasCad || $hasPower || $hasAtemp;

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

        $buf = self::writeUvarint($count);
        $buf .= self::writeString((string) ($track['creator'] ?? ''));
        $buf .= self::writeString((string) ($track['name'] ?? ''));
        $buf .= self::writeString((string) ($track['type'] ?? ''));

        $buf .= self::writeDeltaColumn($lats, self::COORD_SCALE);
        $buf .= self::writeDeltaColumn($lons, self::COORD_SCALE);

        if ($hasEle) {
            $buf .= self::writeOptionalDeltaColumn($eles, $count, self::ELE_SCALE);
        }
        if ($hasTime) {
            $buf .= self::writeOptionalDeltaColumn($times, $count, 1);
        }
        if ($hasSensors) {
            $buf .= self::writeOptionalDeltaColumn($hasHr ? $hrs : [], $count, 1);
            $buf .= self::writeOptionalDeltaColumn($hasCad ? $cads : [], $count, 1);
            $buf .= self::writeOptionalDeltaColumn($hasPower ? $powers : [], $count, 1);
            $buf .= self::writeOptionalDeltaColumn($hasAtemp ? $atemps : [], $count, 1);
        }

        return [$buf, $flags];
    }

    public static function decodeTrack(string $payload, int $flags): array
    {
        $offset = 0;
        $count = self::readUvarint($payload, $offset);
        $creator = self::readString($payload, $offset);
        $name = self::readString($payload, $offset);
        $type = self::readString($payload, $offset);

        $lats = self::readDeltaColumn($payload, $offset, $count, self::COORD_SCALE);
        $lons = self::readDeltaColumn($payload, $offset, $count, self::COORD_SCALE);

        $eles = ($flags & Header::FLAG_ELE) !== 0
            ? self::readOptionalDeltaColumn($payload, $offset, $count, self::ELE_SCALE)
            : array_fill(0, $count, null);

        $times = ($flags & Header::FLAG_TIME) !== 0
            ? self::readOptionalDeltaColumn($payload, $offset, $count, 1)
            : array_fill(0, $count, null);

        if (($flags & Header::FLAG_SENSORS) !== 0) {
            $hrs = self::readOptionalDeltaColumn($payload, $offset, $count, 1);
            $cads = self::readOptionalDeltaColumn($payload, $offset, $count, 1);
            $powers = self::readOptionalDeltaColumn($payload, $offset, $count, 1);
            $atemps = self::readOptionalDeltaColumn($payload, $offset, $count, 1);
        } else {
            $hrs = array_fill(0, $count, null);
            $cads = array_fill(0, $count, null);
            $powers = array_fill(0, $count, null);
            $atemps = array_fill(0, $count, null);
        }

        return [
            'creator' => $creator,
            'name' => $name,
            'type' => $type,
            'lat' => $lats,
            'lon' => $lons,
            'ele' => $eles,
            'time' => $times,
            'hr' => $hrs,
            'cad' => $cads,
            'power' => $powers,
            'atemp' => $atemps,
        ];
    }

    public static function parseGpx(string $xml): array
    {
        $dom = new \DOMDocument();
        $prev = libxml_use_internal_errors(true);
        $loaded = $dom->loadXML($xml, LIBXML_NONET | LIBXML_COMPACT);
        libxml_clear_errors();
        libxml_use_internal_errors($prev);

        if (!$loaded || !$dom->documentElement) {
            throw new \RuntimeException('Invalid GPX XML payload.');
        }

        $root = $dom->documentElement;
        $track = [
            'creator' => $root->getAttribute('creator'),
            'name' => '',
            'type' => '',
            'lat' => [],
            'lon' => [],
            'ele' => [],
            'time' => [],
            'hr' => [],
            'cad' => [],
            'power' => [],
            'atemp' => [],
        ];

        $trks = $dom->getElementsByTagName('trk');
        if ($trks->length > 0) {
            $trk = $trks->item(0);
            foreach ($trk->childNodes as $child) {
                if ($child instanceof \DOMElement) {
                    if ($child->localName === 'name' && $track['name'] === '') {
                        $track['name'] = trim($child->textContent);
                    } elseif ($child->localName === 'type' && $track['type'] === '') {
                        $track['type'] = trim($child->textContent);
                    }
                }
            }
        }

        $trkpts = $dom->getElementsByTagName('trkpt');
        foreach ($trkpts as $pt) {
            if (!$pt instanceof \DOMElement) {
                continue;
            }
            $lat = (float) $pt->getAttribute('lat');
            $lon = (float) $pt->getAttribute('lon');
            $ele = null;
            $time = null;
            $hr = null;
            $cad = null;
            $power = null;
            $atemp = null;

            foreach ($pt->childNodes as $child) {
                if (!$child instanceof \DOMElement) {
                    continue;
                }
                if ($child->localName === 'ele') {
                    $ele = (float) trim($child->textContent);
                } elseif ($child->localName === 'time') {
                    $ts = strtotime(trim($child->textContent));
                    if ($ts !== false) {
                        $time = $ts;
                    }
                } elseif ($child->localName === 'extensions') {
                    self::extractSensors($child, $hr, $cad, $power, $atemp);
                }
            }

            $track['lat'][] = $lat;
            $track['lon'][] = $lon;
            $track['ele'][] = $ele;
            $track['time'][] = $time;
            $track['hr'][] = $hr;
            $track['cad'][] = $cad;
            $track['power'][] =$power;
            $track['atemp'][] =$atemp;
        }

        return $track;
    }

    public static function buildGpxXml(array $track): string
    {
        $creator = htmlspecialchars((string) ($track['creator'] ?? 'GPXM'), ENT_XML1 | ENT_QUOTES, 'UTF-8');
        $name = htmlspecialchars((string) ($track['name'] ?? ''), ENT_XML1 | ENT_QUOTES, 'UTF-8');
        $type = htmlspecialchars((string) ($track['type'] ?? ''), ENT_XML1 | ENT_QUOTES, 'UTF-8');

        $out = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
        $out .= "<gpx version=\"1.1\" creator=\"{$creator}\" xmlns=\"http://www.topografix.com/GPX/1/1\" xmlns:gpxtpx=\"http://www.garmin.com/xmlschemas/TrackPointExtension/v1\">\n";
        $out .= "  <trk>\n";
        if ($name !== '') {
            $out .= "    <name>{$name}</name>\n";
        }
        if ($type !== '') {
            $out .= "    <type>{$type}</type>\n";
        }
        $out .= "    <trkseg>\n";

        $count = count($track['lat'] ?? []);
        for ($i = 0; $i <$count; $i++) {$lat = number_format((float) $track['lat'][$i], 7, '.', '');
            $lon = number_format((float)$track['lon'][$i], 7, '.', '');$ele = $track['ele'][$i] ?? null;
            $time = $track['time'][$i] ?? null;
            $hr = $track['hr'][$i] ?? null;
            $cad = $track['cad'][$i] ?? null;
            $power = $track['power'][$i] ?? null;
            $atemp = $track['atemp'][$i] ?? null;

            $hasSensors = $hr !== null ||$cad !== null || $power !== null ||$atemp !== null;
            if ($ele === null &&$time === null && !$hasSensors) {$out .= "      <trkpt lat=\"{$lat}\" lon=\"{$lon}\"/>\n";
                continue;
            }

            $out .= "      <trkpt lat=\"{$lat}\" lon=\"{$lon}\">\n";
            if ($ele !== null) {
                $out .= '        <ele>' . rtrim(rtrim(number_format((float) $ele, 2, '.', ''), '0'), '.') . "</ele>\n";
            }
            if ($time !== null) {
                $out .= '        <time>' . gmdate('Y-m-d\TH:i:s\Z', (int) $time) . "</time>\n";
            }
            if ($hasSensors) {$out .= "        <extensions>\n";
                if ($power !== null) {
                    $out .= '          <power>' . ((int)$power) . "</power>\n";
                }
                if ($hr !== null ||$cad !== null || $atemp !== null) {$out .= "          <gpxtpx:TrackPointExtension>\n";
                    if ($hr !== null) {
                        $out .= '            <gpxtpx:hr>' . ((int)$hr) . "</gpxtpx:hr>\n";
                    }
                    if ($cad !== null) {
                        $out .= '            <gpxtpx:cad>' . ((int)$cad) . "</gpxtpx:cad>\n";
                    }
                    if ($atemp !== null) {
                        $out .= '            <gpxtpx:atemp>' . ((int)$atemp) . "</gpxtpx:atemp>\n";
                    }
                    $out .= "          </gpxtpx:TrackPointExtension>\n";
                }
                $out .= "        </extensions>\n";
            }
            $out .= "      </trkpt>\n";
        }

        $out .= "    </trkseg>\n";
        $out .= "  </trk>\n";
        $out .= "</gpx>\n";

        return $out;
    }

    private static function extractSensors(
        \DOMElement $el,
        ?int &$hr,
        ?int &$cad,
        ?int &$power,
        ?int &$atemp
    ): void {
        foreach ($el->childNodes as$child) {
            if (!$child instanceof \DOMElement) {
                continue;
            }
            $local = strtolower($child->localName);
            $val = trim($child->textContent);
            if ($local === 'hr' && is_numeric($val)) {
                $hr = (int) round((float)$val);
            } elseif (($local === 'cad' || $local === 'cadence') && is_numeric($val)) {
                $cad = (int) round((float)$val);
            } elseif (($local === 'power' || $local === 'powerinwatts') && is_numeric($val)) {
                $power = (int) round((float)$val);
            } elseif (($local === 'atemp' || $local === 'temp') && is_numeric($val)) {
                $atemp = (int) round((float)$val);
            } elseif ($child->hasChildNodes()) {
                self::extractSensors($child, $hr,$cad, $power,$atemp);
            }
        }
    }

    private static function hasAnyValue(array $values): bool
    {
        foreach ($values as$v) {
            if ($v !== null) {
                return true;
            }
        }
        return false;
    }

    private static function writeDeltaColumn(array $values, int$scale): string
    {
        $out = '';$prev = 0;
        foreach ($values as$v) {
            $scaled = (int) round(((float)$v) * $scale);$out .= self::writeSvarint($scaled -$prev);
            $prev =$scaled;
        }
        return $out;
    }

    private static function readDeltaColumn(string $data, int &$offset, int $count, int$scale): array
    {
        $out = [];$prev = 0;
        for ($i = 0; $i < $count; $i++) {
            $val =$prev + self::readSvarint($data,$offset);
            $prev =$val;
            $out[] = $scale === 1 ?$val : ($val / $scale);
        }
        return $out;
    }

    private static function writeOptionalDeltaColumn(array $values, int $count, int$scale): string
    {
        $bitmapLen = (int) ceil($count / 8);
        $bitmap = str_repeat("\x00", $bitmapLen);
        $deltas = '';$prev = 0;

        for ($i = 0; $i <$count; $i++) {$v = $values[$i] ?? null;
            if ($v === null) {
                continue;
            }
            $byteIdx = intdiv($i, 8);
            $bitIdx =$i % 8;
            $bitmap[$byteIdx] = chr(ord($bitmap[$byteIdx]) | (1 <<$bitIdx));
            $scaled = (int) round(((float)$v) * $scale);$deltas .= self::writeSvarint($scaled -$prev);
            $prev =$scaled;
        }

        return $bitmap .$deltas;
    }

    private static function readOptionalDeltaColumn(string $data, int &$offset, int $count, int$scale): array
    {
        $bitmapLen = (int) ceil($count / 8);
        if ($offset + $bitmapLen > strlen($data)) {
            throw new \RuntimeException('Unexpected end of payload reading presence bitmap.');
        }
        $bitmap = substr($data, $offset,$bitmapLen);
        $offset +=$bitmapLen;

        $out = [];$prev = 0;
        for ($i = 0; $i <$count; $i++) {$byte = ord($bitmap[intdiv($i, 8)]);
            if (($byte & (1 << ($i % 8))) === 0) {$out[] = null;
                continue;
            }
            $val =$prev + self::readSvarint($data,$offset);
            $prev =$val;
            $out[] = $scale === 1 ?$val : ($val / $scale);
        }
        return $out;
    }

    private static function writeString(string $str): string
    {
        return self::writeUvarint(strlen($str)) .$str;
    }

    private static function readString(string $data, int &$offset): string
    {
        $len = self::readUvarint($data,$offset);
        if ($offset + $len > strlen($data)) {
            throw new \RuntimeException('Unexpected end of payload reading string.');
        }
        $str = substr($data, $offset,$len);
        $offset +=$len;
        return $str;
    }

    private static function writeUvarint(int $value): string
    {
        if ($value < 0) {
            throw new \InvalidArgumentException('Unsigned varint cannot be negative.');
        }$out = '';
        while ($value >= 0x80) {$out .= chr(($value & 0x7F) | 0x80);$value >>= 7;
        }
        $out .= chr($value);
        return $out;
    }

    private static function readUvarint(string $data, int &$offset): int
    {
        $len = strlen($data);$result = 0;
        $shift = 0;
        while (true) {
            if ($offset >=$len || $shift >= 64) {
                throw new \RuntimeException('Malformed varint in GPXM payload.');
            }$byte = ord($data[$offset]);
            $offset++;$result |= ($byte & 0x7F) <<$shift;
            if (($byte & 0x80) === 0) {
                return $result;
            }
            $shift += 7;
        }
    }

    private static function writeSvarint(int $value): string
    {
        $zigzag = ($value << 1) ^ ($value >> 63);$out = '';
        for ($i = 0; $i < 10; $i++) {
            $byte =$zigzag & 0x7F;
            $next = ($zigzag >> 7) & 0x01FFFFFFFFFFFFFF;
            if ($next === 0) {
                $out .= chr($byte);
                return $out;
            }
            $out .= chr($byte | 0x80);
            $zigzag =$next;
        }
        return $out;
    }

    private static function readSvarint(string $data, int &$offset): int
    {
        $u = self::readUvarint($data,$offset);
        return (($u >> 1) & 0x7FFFFFFFFFFFFFFF) ^ -($u & 1);
    }
}