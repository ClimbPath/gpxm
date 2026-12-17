# GPXM for PHP

Pure native PHP implementation of the GPXM 1.0 binary container format.

- No Composer required
- No third-party runtime dependencies
- Uses native PHP functions only (`gzdeflate()`, `gzinflate()`, `crc32()`)
- Shared core for both library and CLI usage

## Requirements

- PHP 8.1 or higher
- `zlib` extension enabled (standard in PHP)

## Structure

```text
gpxm-php/
├── src/
│   ├── GPXM.php
│   ├── Encoder.php
│   ├── Decoder.php
│   ├── Header.php
│   ├── Checksum.php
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

## Library Usage

```php
<?php

require __DIR__ . '/autoload.php';

use GPXM\GPXM;

$gpxm = new GPXM();

$gpxm->encodeFile('input.gpx', 'output.gpxm');
$gpxm->decodeFile('output.gpxm', 'restored.gpx');
$header = $gpxm->inspectFile('output.gpxm');

$encoded = $gpxm->encode($gpxString, 6);
$decoded = $gpxm->decode($encoded);
$headerFromMemory = $gpxm->inspect($encoded);
```

## CLI Usage

```bash
php bin/gpxm encode <input.gpx> <output.gpxm> [level 0-9]
php bin/gpxm decode <input.gpxm> <output.gpx>
php bin/gpxm info <input.gpxm>
```

Default compression level is `6`.

On Linux/macOS, you can mark the script executable and run it directly:

```bash
chmod +x bin/gpxm
./bin/gpxm encode input.gpx output.gpxm
```

On Windows (PowerShell or CMD):

```powershell
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" encode "input.gpx" "output.gpxm"
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" decode "output.gpxm" "restored.gpx"
php "D:\Playground\gpxm\gpxm-php\bin\gpxm" info "output.gpxm"
```

## Error Handling

All errors throw an exception extending `GPXM\Exceptions\GPXMException`:

- `InvalidFormatException`: invalid header, magic bytes, version, flags, payload length, compression level, or checksum mismatch
- `CompressionException`: failure during `gzdeflate()` or `gzinflate()`
- `IOException`: file read or write failure

## License

See [`LICENSE`](LICENSE) for details.