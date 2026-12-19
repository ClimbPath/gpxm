# GPXM for PHP

Pure native PHP implementation of the GPXM 1.0 and 2.0 binary container formats.

- No Composer required
- No third-party runtime dependencies
- Uses native PHP functions only (`gzdeflate()`, `gzinflate()`, `crc32()`, `DOMDocument`)
- Shared core for both library and CLI usage
- Backward-compatible support for GPXM 1.0 (`preserve` / `clean`) and GPXM 2.0 (columnar delta encoding)
- Granular v2.0 column & sensor filtering (`--minimal`, `--no-ele`, `--no-time`, `--with-sensors`, `--keep-sensors`, `--remove`)
- Batch directory processing (`--recursive`, `--overwrite`) for `encode`, `compress`, `upgrade`, `decode`, `export`, and `verify`
- Track statistics (`stats`) and version reporting (`version` / `--version` / `-V`)
- Direct export to GeoJSON, Encoded Polyline, and CSV

## Requirements

- PHP 8.1 or higher
- `zlib` extension enabled (standard in PHP)
- `dom` / `libxml` extensions enabled (required for cleaning modes, GPXM 2.0 encoding, and decoding GPXM 1.0 tracks)
- `json` extension enabled (standard in PHP, used for GeoJSON export and `--json` outputs)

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
| Optional elevation / time | Filtered via `Options` / `Cleaner` | Controlled via `--no-ele`, `--no-time`, `--minimal`, or `Options` |
| Optional sensor data | Filtered via `Options` / `Cleaner` | Included via `--with-sensors` or filtered via `--keep-sensors` / `--remove` |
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

### Cleaning with `Options` (GPXM 1.0 & 2.0)

```php
<?php

require __DIR__ . '/autoload.php';

use GPXM\GPXM;
use GPXM\Options;

$gpxm = new GPXM();

$gpxm->encode($gpxString, 6, Options::preserve());
$gpxm->encode($gpxString, 6, Options::cleanDefault());
$gpxm->encode($gpxString, 6, Options::stripExtensions());

$minimalV2 = $gpxm->encodeV2($gpxString, 6, Options::minimal());
$withSensorsV2 = $gpxm->encodeV2($gpxString, 6, Options::withSensors());

$custom = (new Options())
    ->applyKeepSensors('hr,power');
$custom->includeTime = false;
$customV2 = $gpxm->encodeV2($gpxString, 6, $custom);
```

### GPXM 2.0, Upgrading, Verification, Stats, Version, and Exports

```php
<?php

require __DIR__ . '/autoload.php';

use GPXM\GPXM;
use GPXM\Options;

$gpxm = new GPXM();

$encodedV2 = $gpxm->encodeV2($gpxString, 6, false);
$encodedV2Sensors = $gpxm->encodeV2($gpxString, 6, true);
$encodedV2Minimal = $gpxm->encodeV2($gpxString, 6, Options::minimal());

$upgraded = $gpxm->upgrade($encodedV1, 6, Options::withSensors());

$verifiedHeader = $gpxm->verify($encodedV2);
$restoredXml = $gpxm->decode($encodedV2);

$stats = $gpxm->stats($encodedV2);
$version = GPXM::versionInfo();

$geojson = $gpxm->toGeoJson($encodedV2);
$polyline = $gpxm->toPolyline($encodedV2);
$csv = $gpxm->toCsv($encodedV2);
```

## CLI Usage

```bash
php bin/gpxm encode <input.gpx|dir> [output.gpxm|dir] [options]
php bin/gpxm compress <input.gpx|dir> [output.gpxm|dir] [options]
php bin/gpxm upgrade <input.gpxm|dir> [output.gpxm|dir] [options]
php bin/gpxm decode <input.gpxm|dir> <output.gpx|dir> [--recursive] [--overwrite]
php bin/gpxm export <geojson|polyline|csv> <input.gpxm|dir> [output|dir] [--recursive] [--overwrite]
php bin/gpxm verify <input.gpxm|dir> [--recursive]
php bin/gpxm stats <input.gpxm> [--json]
php bin/gpxm info <input.gpxm> [--json]
php bin/gpxm version [--json]
```

If `[output.gpxm]` is omitted for `encode` or `compress`, the output file is written next to the input file with the `.gpxm` extension. For `upgrade`, the default output extension is `.v2.gpxm`. For `export`, the default output extension matches the format (`.geojson`, `.csv`, or `.txt` for `polyline`). Default compression level is `6`.

When a directory is passed as input, the CLI runs in **batch mode** and prints a summary (processed, skipped, failed, and total byte savings). Existing output files are skipped unless `--overwrite` is provided.

### Options

- `--v2`: Encode using GPXM 2.0 delta binary format
- `--version <1|2>`: Select format version (default: `1`)
- `--preserve`: Keep all original GPX bytes (v1 default)
- `--clean`: Remove sensor extensions (`heart-rate`, `cadence`, `power`, `temperature`, `sensors`)
- `--minimal`: Drop sensors, elevation (`ele`), and timestamps (`time`) for maximum compression
- `--strip-extensions`: Remove all GPX `<extensions>` elements
- `--with-sensors`: Include sensor columns (`hr`, `cad`, `power`, `atemp`) in GPXM 2.0
- `--no-ele`: Omit elevation column (`ele`) in GPXM 2.0
- `--no-time`: Omit timestamp column (`time`) in GPXM 2.0
- `--remove <list>`: Comma-separated custom list of targets: `heart-rate` (`hr`), `cadence` (`cad`), `power`, `temperature` (`temp`, `atemp`), `sensors`, `vendor`, `ele`, `time`
- `--keep-sensors <list>`: Keep only the specified sensors in GPXM 2.0: `hr`, `cad`, `power`, `atemp`
- `--level <0-9>`: Compression level (default: `6`)
- `-r`, `--recursive`: Process subdirectories in batch mode
- `--overwrite`: Overwrite existing output files
- `--json`: Output `info`, `stats`, or `version` as JSON

### Examples

```bash
php bin/gpxm compress route.gpx --clean
php bin/gpxm compress route.gpx --remove heart-rate,cadence,power,temperature
php bin/gpxm compress route.gpx --strip-extensions
php bin/gpxm compress route.gpx --preserve --level 9

php bin/gpxm compress route.gpx route_v2.gpxm --v2
php bin/gpxm compress route.gpx route_v2_min.gpxm --v2 --minimal
php bin/gpxm compress route.gpx route_v2_sensors.gpxm --v2 --with-sensors
php bin/gpxm compress route.gpx route_v2_hr.gpxm --v2 --keep-sensors hr,power --no-time
php bin/gpxm upgrade route_v1.gpxm route_v2.gpxm --with-sensors

php bin/gpxm compress ./tracks ./archive --v2 --recursive --overwrite
php bin/gpxm verify ./archive --recursive
php bin/gpxm export geojson ./archive ./exports --recursive

php bin/gpxm verify route_v2.gpxm
php bin/gpxm info route_v2.gpxm --json
php bin/gpxm stats route_v2.gpxm --json
php bin/gpxm version --json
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
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" compress "input.gpx" "output_min.gpxm" --v2 --minimal
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" compress "input.gpx" "output_sensors.gpxm" --v2 --with-sensors
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" upgrade "output_v1.gpxm" "output_v2.gpxm"
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" verify "output.gpxm"
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" stats "output.gpxm" --json
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" info "output.gpxm" --json
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" export geojson "output.gpxm"
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" decode "output.gpxm" "restored.gpx"
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" version --json
```

## Error Handling

All errors throw an exception extending `GPXM\Exceptions\GPXMException`:

- `InvalidFormatException`: invalid header, magic bytes, version, flags, payload length, compression level, checksum mismatch, XML parsing/serialization error (including non-`<gpx>` root in v2), malformed varint/delta stream, unsupported export format, or unknown CLI option/`--remove`/`--keep-sensors` target
- `CompressionException`: failure during `gzdeflate()` or `gzinflate()`
- `IOException`: file read or write failure

## License

See [`LICENSE`](../LICENSE) for details.