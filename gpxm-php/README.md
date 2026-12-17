# GPXM for PHP

Pure native PHP implementation of the GPXM 1.0 binary container format.

- No Composer required
- No third-party runtime dependencies
- Uses native PHP functions only (`gzdeflate()`, `gzinflate()`, `crc32()`, `DOMDocument`)
- Shared core for both library and CLI usage
- Optional namespace-aware GPX cleaning before compression

## Requirements

- PHP 8.1 or higher
- `zlib` extension enabled (standard in PHP)
- `dom` / `libxml` extensions enabled (required only when cleaning modes are used)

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

## Cleaning Modes

By default, GPXM runs in `preserve` mode and compresses the original GPX bytes without parsing XML. When cleaning is enabled, filtering inspects XML namespaces and element structure rather than tag names alone (supporting GPX 1.0/1.1, Garmin `TrackPointExtension` v1/v2, `PowerExtension` v1, `GpxExtensions` v3, and Cluetrust `gpxdata`). Empty wrapper elements (such as `<gpxtpx:TrackPointExtension>` and `<extensions>`) are removed automatically after filtering.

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

### Cleaning with `Options`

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

## CLI Usage

```bash
php bin/gpxm encode <input.gpx> [output.gpxm] [options]
php bin/gpxm compress <input.gpx> [output.gpxm] [options]
php bin/gpxm decode <input.gpxm> <output.gpx>
php bin/gpxm info <input.gpxm>
```

If `[output.gpxm]` is omitted for `encode` or `compress`, the output file is written next to the input file with the `.gpxm` extension. Default compression level is `6`.

### Options

- `--preserve`: Keep all original GPX bytes (default)
- `--clean`: Remove sensor extensions (`heart-rate`, `cadence`, `power`, `temperature`, `sensors`)
- `--strip-extensions`: Remove all GPX `<extensions>` elements
- `--remove <list>`: Comma-separated custom list of targets: `heart-rate` (`hr`), `cadence` (`cad`), `power`, `temperature` (`temp`), `sensors`, `vendor`
- `--level <0-9>`: Compression level (default: `6`)

### Examples

```bash
php bin/gpxm compress route.gpx --clean
php bin/gpxm compress route.gpx --remove heart-rate,cadence,power,temperature
php bin/gpxm compress route.gpx --strip-extensions
php bin/gpxm compress route.gpx --preserve --level 9
```

On Linux/macOS, you can mark the script executable and run it directly:

```bash
chmod +x bin/gpxm
./bin/gpxm compress input.gpx --clean
```

On Windows (PowerShell or CMD):

```powershell
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" compress "input.gpx" "output.gpxm" --clean
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" decode "output.gpxm" "restored.gpx"
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" info "output.gpxm"
```

## Error Handling

All errors throw an exception extending `GPXM\Exceptions\GPXMException`:

- `InvalidFormatException`: invalid header, magic bytes, version, flags, payload length, compression level, checksum mismatch, XML parsing/serialization error during cleaning, or unknown CLI option/`--remove` target
- `CompressionException`: failure during `gzdeflate()` or `gzinflate()`
- `IOException`: file read or write failure

## License

See [`LICENSE`](LICENSE) for details.