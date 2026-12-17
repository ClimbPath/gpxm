# GPXM for Python

Pure native Python implementation of the GPXM 1.0 binary container format.

- Zero third-party dependencies
- Uses Python standard library only (`zlib`, `struct`, `pathlib`, `sys`, `xml.dom.minidom`)
- Shared core for both library and CLI usage
- Bounded decompression to protect against decompression bombs
- Optional namespace-aware GPX cleaning before compression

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
│   └── exceptions.py
├── bin/
│   └── gpxm
└── README.md
```

## Cleaning Modes

By default, GPXM runs in `preserve` mode and compresses the original GPX bytes without parsing XML. When cleaning is enabled, filtering inspects XML namespaces and element structure rather than tag names alone (supporting GPX 1.0/1.1, Garmin `TrackPointExtension` v1/v2, `PowerExtension` v1, `GpxExtensions` v3, and Cluetrust `gpxdata`). Empty wrapper elements (such as `<gpxtpx:TrackPointExtension>` and `<extensions>`) are removed automatically after filtering.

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

### Cleaning with `Options`

```python
from gpxm import GPXM, Options

gpxm = GPXM()

gpxm.encode_file("route.gpx", "route.gpxm", options=Options.preserve())
gpxm.encode_file("route.gpx", "route_clean.gpxm", options=Options.clean_default())
gpxm.encode_file("route.gpx", "route_min.gpxm", options=Options.strip_all_extensions())

custom = Options(
    clean=True,
    remove_heart_rate=True,
    remove_cadence=True,
    remove_power=True,
    remove_temperature=True,
    remove_sensors=False,
    remove_vendor_metadata=True,
)

gpxm.encode_file("route.gpx", "route_custom.gpxm", level=6, options=custom)
```

## CLI Usage

```bash
python bin/gpxm encode <input.gpx> [output.gpxm] [options]
python bin/gpxm compress <input.gpx> [output.gpxm] [options]
python bin/gpxm decode <input.gpxm> <output.gpx>
python bin/gpxm info <input.gpxm>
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
python bin/gpxm compress route.gpx --clean
python bin/gpxm compress route.gpx --remove heart-rate,cadence,power,temperature
python bin/gpxm compress route.gpx --strip-extensions
python bin/gpxm compress route.gpx --preserve --level 9
```

On Linux/macOS, you can mark the script executable and run it directly:

```bash
chmod +x bin/gpxm
./bin/gpxm compress input.gpx --clean
```

On Windows (PowerShell or CMD):

```powershell
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" compress "input.gpx" "output.gpxm" --clean
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" decode "output.gpxm" "restored.gpx"
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" info "output.gpxm"
```

## Error Handling

All errors raise an exception inheriting from `gpxm.GPXMError`:

- `InvalidFormatError`: invalid input type, header, magic bytes, version, flags, payload length, compression level, trailing data, size limit violation, checksum mismatch, XML parsing error during cleaning, or unknown CLI option/`--remove` target
- `CompressionError`: failure during `zlib` deflate or inflate
- `IOErrorGPXM`: file read or write failure

## License

See the root [`LICENSE`](../LICENSE) file for details.