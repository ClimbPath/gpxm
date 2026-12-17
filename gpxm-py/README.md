# GPXM for Python

Pure native Python implementation of the GPXM 1.0 binary container format.

- Zero third-party dependencies
- Uses Python standard library only (`zlib`, `struct`, `pathlib`, `sys`)
- Shared core for both library and CLI usage
- Bounded decompression to protect against decompression bombs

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
│   └── exceptions.py
├── bin/
│   └── gpxm
└── README.md
```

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

## CLI Usage

```bash
python bin/gpxm encode <input.gpx> <output.gpxm> [level 0-9]
python bin/gpxm decode <input.gpxm> <output.gpx>
python bin/gpxm info <input.gpxm>
```

Default compression level is `6`.

On Linux/macOS, you can mark the script executable and run it directly:

```bash
chmod +x bin/gpxm
./bin/gpxm encode input.gpx output.gpxm
```

On Windows (PowerShell or CMD):

```powershell
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" encode "input.gpx" "output.gpxm"
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" decode "output.gpxm" "restored.gpx"
python "D:\Playground\gpxm\gpxm-py\bin\gpxm" info "output.gpxm"
```

## Error Handling

All errors raise an exception inheriting from `gpxm.GPXMError`:

- `InvalidFormatError`: invalid input type, header, magic bytes, version, flags, payload length, compression level, trailing data, size limit violation, or checksum mismatch
- `CompressionError`: failure during `zlib` deflate or inflate
- `IOErrorGPXM`: file read or write failure

## License

See the root [`LICENSE`](../LICENSE) file for details.