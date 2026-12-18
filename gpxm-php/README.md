# GPXM for PHP

Pure native PHP implementation of the GPXM 1.0 and 2.0 binary container formats.

- No Composer required
- No third-party runtime dependencies
- Uses native PHP functions only (`gzdeflate()`, `gzinflate()`, `crc32()`, `DOMDocument`)
- Shared core for both library and CLI usage
- Backward-compatible support for GPXM 1.0 (`preserve` / `clean`) and GPXM 2.0 (columnar delta encoding)
- Direct export to GeoJSON, Encoded Polyline, and CSV

## Requirements

- PHP 8.1 or higher
- `zlib` extension enabled (standard in PHP)
- `dom` / `libxml` extensions enabled (required for cleaning modes, GPXM 2.0 encoding, and decoding GPXM 1.0 tracks)
- `json` extension enabled (standard in PHP, used for GeoJSON export and `info --json`)

## Structure

```text
gpxm-php/
├── src/
│   ├── GPXM.php
│   ├── Encoder.php
│   ├── Decoder.php
│   ├── Header.php
│   ├── Checksum.php
│   ├── Options.php
│   ├── Cleaner.php
│   ├── Varint.php
│   ├── DeltaCodec.php
│   ├── Exporter.php
│   └── Exceptions/
│       ├── GPXMException.php
│       ├── InvalidFormatException.php
│       ├── CompressionException.php
│       └── IOException.php
├── bin/
│   └── gpxm
├── autoload.php
├── README.md
└── LICENSE
```

## Format Versions

| Feature | GPXM 1.0 (default) | GPXM 2.0 (`--v2`) |
| :--- | :--- | :--- |
| Header | 18 bytes (`version = 0x01`, `flags = 0x00`) | 18 bytes (`version = 0x02`, bitfield `flags`) |
| Payload | Raw XML bytes (compressed with raw DEFLATE) | Columnar (SoA) Delta + ZigZag + Varint (compressed with raw DEFLATE) |
| Byte-for-byte XML restoration | Yes (in `preserve` mode) | No (rebuilds valid GPX 1.1 XML from numeric columns) |
| Optional sensor data | Filtered via `Options` / `Cleaner` | Included via `--with-sensors` / `$includeSensors = true` |
| Automatic detection on decode | Yes | Yes |

### GPXM 2.0 Header Flags

- `0x01` (`FLAG_DELTA`): Delta-encoded binary payload
- `0x02` (`FLAG_ELE`): Includes elevation column (`ele`)
- `0x04` (`FLAG_TIME`): Includes timestamp column (`time`)
- `0x08` (`FLAG_SENSORS`): Includes sensor columns (`hr`, `cad`, `power`, `atemp`)

## Cleaning Modes (GPXM 1.0)

By default, GPXM 1.0 runs in `preserve` mode and compresses the original GPX bytes without parsing XML. When cleaning is enabled, filtering inspects XML namespaces and element structure rather than tag names alone (supporting GPX 1.0/1.1, Garmin `TrackPointExtension` v1/v2, `PowerExtension` v1, `GpxExtensions` v3, and Cluetrust `gpxdata`). Empty wrapper elements (such as `<gpxtpx:TrackPointExtension>` and `<extensions>`) are removed automatically after filtering.

| Data | `preserve` (default) | `clean` | `strip-extensions` |
| :--- | :--- | :--- | :--- |
| GPS coordinates, elevation, timestamps | Keep | Keep | Keep |
| Track name and description | Keep | Keep | Keep |
| Heart rate | Keep | Remove | Remove |
| Cadence | Keep | Remove | Remove |
| Power (Watts) | Keep | Remove | Remove |
| Temperature | Keep | Remove | Remove |
| Other sensor data (`depth`, `speed`, `course`, `bearing`, `distance`, `seaLevelPressure`) | Keep | Remove | Remove |
| Garmin vendor metadata (`GpxExtensions/v3`) | Keep | Keep (customizable) | Remove |
| All other `<extensions>` elements | Keep | Keep | Remove |

## Library Usage

```php
<?php

require __DIR__ . '/autoload.php';

use GPXM\GPXM;
use GPXM\Options;

$gpxm = new GPXM();

$gpxm->encodeFile('input.gpx', 'output.gpxm');
$gpxm->decodeFile('output.gpxm', 'restored.gpx');
$header = $gpxm->inspectFile('output.gpxm');

$encoded = $gpxm->encode($gpxString, 6);
$decoded = $gpxm->decode($encoded);
$headerFromMemory = $gpxm->inspect($encoded);
```

### Cleaning with `Options` (GPXM 1.0)

```php
<?php

require __DIR__ . '/autoload.php';

use GPXM\GPXM;
use GPXM\Options;

$gpxm = new GPXM();

$gpxm->encodeFile('route.gpx', 'route.gpxm', options: Options::preserve());
$gpxm->encodeFile('route.gpx', 'route_clean.gpxm', options: Options::clean());
$gpxm->encodeFile('route.gpx', 'route_min.gpxm', options: Options::stripExtensions());

$options = new Options();
$options->clean = true;
$options->removeHeartRate = true;
$options->removeCadence = true;
$options->removePower = true;
$options->removeTemperature = true;
$options->removeSensors = false;
$options->removeVendorMetadata = true;

$gpxm->encodeFile('route.gpx', 'route_custom.gpxm', level: 6, options: $options);
```

### GPXM 2.0, Upgrading, Verification, and Exports

```php
<?php

require __DIR__ . '/autoload.php';

use GPXM\GPXM;

$gpxm = new GPXM();

$gpxm->encodeV2File('route.gpx', 'route_v2.gpxm', level: 6, includeSensors: false);
$gpxm->encodeV2File('route.gpx', 'route_v2_sensors.gpxm', level: 6, includeSensors: true);

$gpxm->upgradeFile('route_v1.gpxm', 'route_upgraded_v2.gpxm', level: 6, includeSensors: false);

$verifiedHeader = $gpxm->verifyFile('route_v2.gpxm');
$restoredXml = $gpxm->decode($encodedV2);

$gpxm->exportFile('geojson', 'route_v2.gpxm', 'route.geojson');
$gpxm->exportFile('polyline', 'route_v2.gpxm', 'route.txt');
$gpxm->exportFile('csv', 'route_v2.gpxm', 'route.csv');
```

## CLI Usage

```bash
php bin/gpxm encode <input.gpx> [output.gpxm] [options]
php bin/gpxm compress <input.gpx> [output.gpxm] [options]
php bin/gpxm upgrade <input.gpxm> [output.gpxm] [--with-sensors] [--level <0-9>]
php bin/gpxm decode <input.gpxm> <output.gpx>
php bin/gpxm export <geojson|polyline|csv> <input.gpxm> [output]
php bin/gpxm verify <input.gpxm>
php bin/gpxm info <input.gpxm> [--json]
```

If `[output.gpxm]` is omitted for `encode` or `compress`, the output file is written next to the input file with the `.gpxm` extension. For `upgrade`, the default output extension is `.v2.gpxm`. For `export`, the default output extension matches the format (`.geojson`, `.csv`, or `.txt` for `polyline`). Default compression level is `6`.

### Options

- `--v2`: Encode using GPXM 2.0 delta binary format
- `--version <1|2>`: Select format version (default: `1`)
- `--with-sensors`: Include sensor columns (`hr`, `cad`, `power`, `atemp`) in GPXM 2.0
- `--preserve`: Keep all original GPX bytes (v1 default)
- `--clean`: Remove sensor extensions (`heart-rate`, `cadence`, `power`, `temperature`, `sensors`) (v1)
- `--strip-extensions`: Remove all GPX `<extensions>` elements (v1)
- `--remove <list>`: Comma-separated custom list of targets: `heart-rate` (`hr`), `cadence` (`cad`), `power`, `temperature` (`temp`), `sensors`, `vendor` (v1)
- `--level <0-9>`: Compression level (default: `6`)
- `--json`: Output `info` as JSON

### Examples

```bash
php bin/gpxm compress route.gpx --clean
php bin/gpxm compress route.gpx --remove heart-rate,cadence,power,temperature
php bin/gpxm compress route.gpx --strip-extensions
php bin/gpxm compress route.gpx --preserve --level 9

php bin/gpxm compress route.gpx route_v2.gpxm --v2
php bin/gpxm compress route.gpx route_v2_sensors.gpxm --v2 --with-sensors
php bin/gpxm upgrade route_v1.gpxm route_v2.gpxm

php bin/gpxm verify route_v2.gpxm
php bin/gpxm info route_v2.gpxm --json
php bin/gpxm export geojson route_v2.gpxm
php bin/gpxm export polyline route_v2.gpxm
php bin/gpxm export csv route_v2.gpxm
```

On Linux/macOS, you can mark the script executable and run it directly:

```bash
chmod +x bin/gpxm
./bin/gpxm compress input.gpx --v2
```

On Windows (PowerShell or CMD):

```powershell
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" compress "input.gpx" "output.gpxm" --v2
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" upgrade "output_v1.gpxm" "output_v2.gpxm"
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" verify "output.gpxm"
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" export geojson "output.gpxm"
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" decode "output.gpxm" "restored.gpx"
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" info "output.gpxm" --json
```

## Error Handling

All errors throw an exception extending `GPXM\Exceptions\GPXMException`:

- `InvalidFormatException`: invalid header, magic bytes, version, flags, payload length, compression level, checksum mismatch, XML parsing/serialization error (including non-`<gpx>` root in v2), malformed varint/delta stream, unsupported export format, or unknown CLI option/`--remove` target
- `CompressionException`: failure during `gzdeflate()` or `gzinflate()`
- `IOException`: file read or write failure

## License

See [`LICENSE`](../LICENSE) for details.