# GPXM for Go

Pure native Go implementation of the GPXM 1.0 and 2.0 binary container formats.

- Zero third-party dependencies
- Uses Go standard library only (`compress/flate`, `hash/crc32`, `encoding/binary`, `encoding/xml`, `encoding/json`, `os`, `path/filepath`)
- Compiles to a single standalone CLI binary with shared core library
- Bounded decompression to protect against decompression bombs
- Backward-compatible support for GPXM 1.0 (`preserve` / `clean`) and GPXM 2.0 (columnar delta encoding)
- Direct export to GeoJSON, Encoded Polyline, and CSV

## Requirements

- Go `1.22` or higher

## Structure

```text
gpxm-go/
├── cmd/
│   └── gpxm/
│       └── main.go
├── go.mod
├── gpxm.go
├── encoder.go
├── decoder.go
├── header.go
├── checksum.go
├── varint.go
├── delta.go
├── exporter.go
├── options.go
├── cleaner.go
├── errors.go
└── README.md
```

## Format Versions

| Feature | GPXM 1.0 (default) | GPXM 2.0 (`--v2`) |
| :--- | :--- | :--- |
| Header | 18 bytes (`version = 0x01`, `flags = 0x00`) | 18 bytes (`version = 0x02`, bitfield `flags`) |
| Payload | Raw XML bytes (compressed with raw DEFLATE) | Columnar (SoA) Delta + ZigZag + Varint (compressed with raw DEFLATE) |
| Byte-for-byte XML restoration | Yes (in `preserve` mode) | No (rebuilds valid GPX 1.1 XML from numeric columns) |
| Optional sensor data | Filtered via `Options` / `Cleaner` | Included via `--with-sensors` / `includeSensors = true` |
| Automatic detection on decode | Yes | Yes |

### GPXM 2.0 Header Flags

- `0x01` (`FlagDelta`): Delta-encoded binary payload
- `0x02` (`FlagEle`): Includes elevation column (`ele`)
- `0x04` (`FlagTime`): Includes timestamp column (`time`)
- `0x08` (`FlagSensors`): Includes sensor columns (`hr`, `cad`, `power`, `atemp`)

## Cleaning Modes (GPXM 1.0)

By default, GPXM 1.0 runs in `preserve` mode and compresses the original GPX bytes without parsing XML. When cleaning is enabled, filtering inspects XML namespaces and element structure rather than tag names alone (supporting GPX 1.0/1.1, Garmin `TrackPointExtension` v1/v2, `PowerExtension` v1, `GpxExtensions` v3, and Cluetrust `gpxdata`).

| Data | `PreserveOptions()` (default) | `CleanOptions()` | `StripExtensionsOptions()` |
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

```go
package main

import (
	"fmt"
	"log"

	"gpxm"
)

func main() {
	client := gpxm.New(gpxm.DefaultMaxOutputSize)

	if _, err := client.EncodeFile("input.gpx", "output_v1.gpxm", gpxm.DefaultLevel, gpxm.PreserveOptions()); err != nil {
		log.Fatal(err)
	}

	if _, err := client.EncodeV2File("input.gpx", "output_v2.gpxm", gpxm.DefaultLevel, false); err != nil {
		log.Fatal(err)
	}

	if _, err := client.UpgradeFile("output_v1.gpxm", "upgraded_v2.gpxm", gpxm.DefaultLevel, false); err != nil {
		log.Fatal(err)
	}

	header, err := client.VerifyFile("output_v2.gpxm")
	if err != nil {
		log.Fatal(err)
	}
	fmt.Printf("Verified v%d, CRC-32: %08X\n", header.Version, header.Checksum)

	if err := client.ExportFile("geojson", "output_v2.gpxm", "output.geojson"); err != nil {
		log.Fatal(err)
	}

	if _, err := client.DecodeFile("output_v2.gpxm", "restored.gpx"); err != nil {
		log.Fatal(err)
	}
}
```

`DefaultMaxOutputSize` is `67108864` bytes (64 MiB), and `DefaultLevel` is `6` (valid range: `0`–`9`).

## CLI Usage

Build the binary:

```bash
cd gpxm-go
go build -o gpxm ./cmd/gpxm
```

Commands:

```bash
./gpxm encode <input.gpx> [output.gpxm] [options]
./gpxm compress <input.gpx> [output.gpxm] [options]
./gpxm upgrade <input.gpxm> [output.gpxm] [--with-sensors] [--level <0-9>]
./gpxm decode <input.gpxm> <output.gpx>
./gpxm export <geojson|polyline|csv> <input.gpxm> [output]
./gpxm verify <input.gpxm>
./gpxm info <input.gpxm> [--json]
```

If `[output.gpxm]` is omitted for `encode` or `compress`, the output file is written next to the input file with the `.gpxm` extension. For `upgrade`, the default extension is `.v2.gpxm`. For `export`, the default extension matches the format (`.geojson`, `.csv`, or `.txt` for `polyline`).

### Options

- `--v2`: Encode using GPXM 2.0 delta binary format
- `--version <1|2>`: Select format version (default: `1`)
- `--with-sensors`: Include sensor columns (`hr`, `cad`, `power`, `atemp`) in GPXM 2.0
- `--preserve`: Keep all original GPX bytes (v1 default)
- `--clean`: Remove sensor extensions (v1)
- `--strip-extensions`: Remove all GPX `<extensions>` elements (v1)
- `--remove <list>`: Comma-separated custom list of targets: `heart-rate` (`hr`), `cadence` (`cad`), `power`, `temperature` (`temp`), `sensors`, `vendor` (v1)
- `--level <0-9>`: Compression level (default: `6`)
- `--json`: Output `info` as JSON

### Examples

```bash
./gpxm compress route.gpx --clean
./gpxm compress route.gpx route_v2.gpxm --v2
./gpxm compress route.gpx route_v2_sensors.gpxm --v2 --with-sensors
./gpxm upgrade route_v1.gpxm route_v2.gpxm
./gpxm verify route_v2.gpxm
./gpxm info route_v2.gpxm --json
./gpxm export geojson route_v2.gpxm
./gpxm decode route_v2.gpxm restored.gpx
```

## Error Handling

All returned errors wrap one of these sentinel errors (check with `errors.Is`):

- `ErrInvalidFormat`: invalid header, magic bytes, version, flags, payload length, compression level, size limit violation, checksum mismatch, XML parsing error (including non-`<gpx>` root in v2), malformed varint/delta stream, trailing bytes, or unsupported export format
- `ErrCompression`: failure during raw DEFLATE encoding or decoding
- `ErrIO`: file read or write failure

## License

See the root [`LICENSE`](../LICENSE) file for details.