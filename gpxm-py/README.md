# GPXM for Python

Pure native Python implementation of the GPXM 1.0 and 2.0 binary container formats.

- Zero third-party dependencies
- Uses Python standard library only (`zlib`, `struct`, `json`, `datetime`, `pathlib`, `sys`, `xml.dom.minidom`)
- Shared core for both library and CLI usage
- Bounded decompression to protect against decompression bombs
- Backward-compatible support for GPXM 1.0 (`preserve` / `clean`) and GPXM 2.0 (columnar delta encoding)
- Granular v2.0 column & sensor filtering (`--minimal`, `--no-ele`, `--no-time`, `--with-sensors`, `--keep-sensors`, `--remove`)
- Batch directory processing (`--recursive`, `--overwrite`) for `encode`, `compress`, `upgrade`, `decode`, `export`, and `verify`
- Track statistics (`stats`) and version reporting (`version` / `--version` / `-V`)
- Direct export to GeoJSON, Encoded Polyline, and CSV

## Requirements

- Python 3.10 or higher

## Structure

```text
gpxm-py/
├── gpxm/
│   ├── __init__.py
│   ├── gpxm.py
│   ├── encoder.py
│   ├── decoder.py
│   ├── header.py
│   ├── checksum.py
│   ├── options.py
│   ├── cleaner.py
│   ├── varint.py
│   ├── delta_codec.py
│   ├── exporter.py
│   └── exceptions.py
├── bin/
│   └── gpxm
└── README.md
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

| Data | `preserve` (default) | `clean` | `strip_extensions` |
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

```python
import sys
sys.path.insert(0, "path/to/gpxm-py")

from gpxm import GPXM

gpxm = GPXM(max_output_size=64 * 1024 * 1024)

gpxm.encode_file("input.gpx", "output.gpxm", level=6)
header = gpxm.inspect_file("output.gpxm")
gpxm.decode_file("output.gpxm", "restored.gpx")

encoded = gpxm.encode(gpx_bytes_or_str, level=6)
decoded_bytes = gpxm.decode(encoded)
decoded_text = gpxm.decode_text(encoded)
header_from_memory = gpxm.inspect(encoded)
```

`max_output_size` defaults to `67108864` bytes (64 MiB).

### Cleaning & Filtering with `Options` (GPXM 1.0 & 2.0)

```python
from gpxm import GPXM, Options

gpxm = GPXM()

gpxm.encode_file("route.gpx", "route.gpxm", options=Options.preserve())
gpxm.encode_file("route.gpx", "route_clean.gpxm", options=Options.clean_default())
gpxm.encode_file("route.gpx", "route_min.gpxm", options=Options.strip_all_extensions())

gpxm.encode_v2_file("route.gpx", "route_v2_min.gpxm", options=Options.minimal())
gpxm.encode_v2_file("route.gpx", "route_v2_sensors.gpxm", options=Options.with_sensors())

custom = Options().apply_keep_sensors("hr,power")
custom.include_time = False
gpxm.encode_v2_file("route.gpx", "route_v2_custom.gpxm", level=6, options=custom)
```

### GPXM 2.0, Upgrading, Verification, Stats, Version, and Exports

```python
from gpxm import GPXM, Options

gpxm = GPXM()

gpxm.encode_v2_file("route.gpx", "route_v2.gpxm", level=6, include_sensors=False)
gpxm.encode_v2_file("route.gpx", "route_v2_sensors.gpxm", level=6, include_sensors=True)

gpxm.upgrade_file("route_v1.gpxm", "route_upgraded_v2.gpxm", level=6, options=Options.with_sensors())

verified_header = gpxm.verify_file("route_v2.gpxm")
stats = gpxm.stats_file("route_v2.gpxm")
version = GPXM.version_info()

gpxm.export_file("geojson", "route_v2.gpxm", "route.geojson")
gpxm.export_file("polyline", "route_v2.gpxm", "route.txt")
gpxm.export_file("csv", "route_v2.gpxm", "route.csv")
```

## CLI Usage

```bash
python bin/gpxm encode <input.gpx|dir> [output.gpxm|dir] [options]
python bin/gpxm compress <input.gpx|dir> [output.gpxm|dir] [options]
python bin/gpxm upgrade <input.gpxm|dir> [output.gpxm|dir] [options]
python bin/gpxm decode <input.gpxm|dir> <output.gpx|dir> [--recursive] [--overwrite]
python bin/gpxm export <geojson|polyline|csv> <input.gpxm|dir> [output|dir] [--recursive] [--overwrite]
python bin/gpxm verify <input.gpxm|dir> [--recursive]
python bin/gpxm stats <input.gpxm> [--json]
python bin/gpxm info <input.gpxm> [--json]
python bin/gpxm version [--json]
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
python bin/gpxm compress route.gpx --clean
python bin/gpxm compress route.gpx --remove heart-rate,cadence,power,temperature
python bin/gpxm compress route.gpx --strip-extensions
python bin/gpxm compress route.gpx --preserve --level 9

python bin/gpxm compress route.gpx route_v2.gpxm --v2
python bin/gpxm compress route.gpx route_v2_min.gpxm --v2 --minimal
python bin/gpxm compress route.gpx route_v2_sensors.gpxm --v2 --with-sensors
python bin/gpxm compress route.gpx route_v2_hr.gpxm --v2 --keep-sensors hr,power --no-time
python bin/gpxm upgrade route_v1.gpxm route_v2.gpxm --with-sensors

python bin/gpxm compress ./tracks ./archive --v2 --recursive --overwrite
python bin/gpxm verify ./archive --recursive
python bin/gpxm export geojson ./archive ./exports --recursive

python bin/gpxm verify route_v2.gpxm
python bin/gpxm info route_v2.gpxm --json
python bin/gpxm stats route_v2.gpxm --json
python bin/gpxm version --json
python bin/gpxm export geojson route_v2.gpxm
python bin/gpxm export polyline route_v2.gpxm
python bin/gpxm export csv route_v2.gpxm
```

On Windows (PowerShell or CMD):

```powershell
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" compress "input.gpx" "output.gpxm" --v2
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" compress "input.gpx" "output_min.gpxm" --v2 --minimal
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" compress "input.gpx" "output_sensors.gpxm" --v2 --with-sensors
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" upgrade "output_v1.gpxm" "output_v2.gpxm"
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" verify "output.gpxm"
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" stats "output.gpxm" --json
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" info "output.gpxm" --json
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" export geojson "output.gpxm"
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" decode "output.gpxm" "restored.gpx"
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" version --json
```

## Error Handling

All errors raise an exception inheriting from `gpxm.GPXMError`:

- `InvalidFormatError`: invalid input type, header, magic bytes, version, flags, payload length, compression level, trailing data, size limit violation, checksum mismatch, XML parsing error (including non-`<gpx>` root in v2), malformed varint/delta stream, unsupported export format, or unknown CLI option/`--remove`/`--keep-sensors` target
- `CompressionError`: failure during `zlib` deflate or inflate
- `IOErrorGPXM`: file read or write failure

## License

See the root [`LICENSE`](../LICENSE) file for details.