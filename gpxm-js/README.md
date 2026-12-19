# GPXM for JavaScript

Pure native ES Module implementation of the GPXM 1.0 and 2.0 binary container formats.

- Zero third-party dependencies
- No build step required
- Uses native Web APIs only (`CompressionStream`, `DecompressionStream`, `DataView`, `Uint8Array`, `BigInt`, `TextEncoder`, `TextDecoder`, `DOMParser`, `XMLSerializer`)
- Works in modern browsers, Node.js, Deno, and Bun
- Backward-compatible support for GPXM 1.0 (`preserve` / `clean`) and GPXM 2.0 (columnar delta encoding)
- Granular v2.0 column & sensor filtering via `Options` (`minimal()`, `withSensors()`, `includeEle`, `includeTime`, `applyKeepSensors()`, `applyRemoveList()`)
- Track statistics (`stats()`) and version info (`GPXM.versionInfo()`)
- Direct export to GeoJSON, Encoded Polyline, and CSV

## Requirements

- An environment supporting ES Modules, `BigInt`, and Web Compression Streams (`deflate-raw`):
  - Modern browsers (Chrome 103+, Firefox 113+, Safari 16.4+)
  - Node.js 18+
  - Deno / Bun
- `DOMParser` API (required for cleaning modes, GPXM 2.0 encoding, and decoding GPXM 1.0 tracks)
- `XMLSerializer` API (required for cleaning modes)

## Structure

```text
gpxm-js/
├── src/
│   ├── exceptions.js
│   ├── checksum.js
│   ├── header.js
│   ├── options.js
│   ├── cleaner.js
│   ├── varint.js
│   ├── delta-codec.js
│   ├── exporter.js
│   ├── encoder.js
│   ├── decoder.js
│   └── gpxm.js
├── index.js
└── README.md
```

## Format Versions

| Feature | GPXM 1.0 (default) | GPXM 2.0 (`encodeV2`) |
| :--- | :--- | :--- |
| Header | 18 bytes (`version = 0x01`, `flags = 0x00`) | 18 bytes (`version = 0x02`, bitfield `flags`) |
| Payload | Raw XML bytes (compressed with raw DEFLATE) | Columnar (SoA) Delta + ZigZag + Varint (compressed with raw DEFLATE) |
| Byte-for-byte XML restoration | Yes (in `preserve` mode) | No (rebuilds valid GPX 1.1 XML from numeric columns) |
| Optional elevation / time | Filtered via `Options` / `Cleaner` | Controlled via `Options` (`minimal()`, `includeEle`, `includeTime`) |
| Optional sensor data | Filtered via `Options` / `Cleaner` | Controlled via `boolean` or `Options` (`withSensors()`, `applyKeepSensors()`, `applyRemoveList()`) |
| Automatic detection on decode | Yes | Yes |

### GPXM 2.0 Header Flags

- `0x01` (`FLAG_DELTA`): Delta-encoded binary payload
- `0x02` (`FLAG_ELE`): Includes elevation column (`ele`)
- `0x04` (`FLAG_TIME`): Includes timestamp column (`time`)
- `0x08` (`FLAG_SENSORS`): Includes sensor columns (`hr`, `cad`, `power`, `atemp`)

## Cleaning Modes (GPXM 1.0)

By default, GPXM 1.0 runs in `preserve` mode and compresses the original GPX bytes without parsing XML. When cleaning is enabled, filtering inspects XML namespaces and element structure rather than tag names alone (supporting GPX 1.0/1.1, Garmin `TrackPointExtension` v1/v2, `PowerExtension` v1, `GpxExtensions` v3, and Cluetrust `gpxdata`). Empty wrapper elements (such as `<gpxtpx:TrackPointExtension>` and `<extensions>`) are removed automatically after filtering.

| Data | `preserve` (default) | `clean` | `stripExtensions` |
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

## Usage

```js
import { GPXM } from './gpxm-js/index.js';

const gpxm = new GPXM();

const encoded = await gpxm.encode(gpxString);
const header = gpxm.inspect(encoded);
const decodedBytes = await gpxm.decode(encoded);
const decodedText = await gpxm.decodeText(encoded);
```

### Direct Import (Self-Hosted)

You can also load the module directly in the browser without installing any package:

```js
import { GPXM, Options } from '[https://gpxm.climbpath.eu/js/gpxm-js/index.js](https://gpxm.climbpath.eu/js/gpxm-js/index.js)';
```

When hosting `gpxm-js` on your own server, set the following HTTP headers so browsers can load it across origins:

```text
Content-Type: application/javascript; charset=utf-8
Access-Control-Allow-Origin: *
```

### Decoder Options

You can configure a maximum allowed output size in bytes when creating `GPXM` or `Decoder` (defaults to `64 MiB`):

```js
const gpxm = new GPXM(32 * 1024 * 1024);
```

### Cleaning & Filtering with `Options` (GPXM 1.0 & 2.0)

```js
import { GPXM, Options } from './gpxm-js/index.js';

const gpxm = new GPXM();

const preserved = await gpxm.encode(gpxString, 6, Options.preserve());
const cleaned = await gpxm.encode(gpxString, 6, Options.cleanDefault());
const stripped = await gpxm.encode(gpxString, 6, Options.stripExtensions());

const minimalV2 = await gpxm.encodeV2(gpxString, 6, Options.minimal());
const sensorsV2 = await gpxm.encodeV2(gpxString, 6, Options.withSensors());

const custom = new Options().applyKeepSensors('hr,power');
custom.includeTime = false;
const customV2 = await gpxm.encodeV2(gpxString, 6, custom);

const removed = new Options().applyRemoveList('atemp,cad,ele');
const removedV2 = await gpxm.encodeV2(gpxString, 6, removed);
```

### GPXM 2.0, Upgrading, Verification, Stats, Version, and Exports

```js
import { GPXM, Options } from './gpxm-js/index.js';

const gpxm = new GPXM();

const v2 = await gpxm.encodeV2(gpxString, 6, false);
const v2Sensors = await gpxm.encodeV2(gpxString, 6, true);
const v2Minimal = await gpxm.encodeV2(gpxString, 6, Options.minimal());

const upgraded = await gpxm.upgrade(encodedV1, 6, Options.withSensors());
const verifiedHeader = await gpxm.verify(v2);
const restoredXml = await gpxm.decode(v2);

const stats = await gpxm.stats(v2);
const version = GPXM.versionInfo();

const geojson = await gpxm.toGeoJson(v2);
const polyline = await gpxm.toPolyline(v2);
const csv = await gpxm.toCsv(v2);
```

### `stats()` Output Structure

`await gpxm.stats(gpxmData)` returns metadata, geometry, elevation, time, and sensor summaries directly from a GPXM 1.0 or 2.0 container:

- `version`, `flags`, `originalSize`, `compressedSize`, `totalSize`, `crc32`
- `creator`, `name`, `type`
- `points`, `distanceKm`
- `bounds`: `{ minLat, maxLat, minLon, maxLon }` (or `null` if empty)
- `elevation`: `{ min, max, gain, loss }` (or `null` if omitted)
- `time`: `{ start, end, durationSeconds }` (or `null` if omitted)
- `sensors`: `{ hr?, cad?, power?, atemp? }`, each with `{ min, max, avg }`

## Security

- Strict validation of input types, magic bytes, version, flags, payload length, and CRC-32 checksum.
- Bounded streaming decompression cancels the stream immediately if output exceeds the header `originalSize` or `maxOutputSize` (protects against decompression bombs).
- Bounds-checked `BigInt` varint decoding and rejection of trailing bytes in GPXM 2.0 delta payloads.
- Safe `Uint8Array` slicing respecting `byteOffset` and `byteLength`.
- UTF-8 decoding uses `{ fatal: true }` to reject malformed byte sequences.

## Notes

- The standard Web `CompressionStream('deflate-raw')` API does not expose a compression level parameter (`0`–`9`), so in browsers the runtime engine's default level is used. In Node.js, `node:zlib` is used with the specified level.
- Files encoded with `gpxm-js` are compatible with `gpxm-php`, `gpxm-py`, `gpxm-dart`, `gpxm-go`, and `gpxm-rust` and vice versa.

## Error Handling

All errors extend `GPXMError`:

- `InvalidFormatError`: invalid input type, header, magic bytes, version, flags, payload length, compression level, size limit exceeded, checksum mismatch, missing `DOMParser`/`XMLSerializer` APIs, XML parsing error (including non-`<gpx>` root in v2), or malformed varint/delta stream
- `CompressionError`: missing Web Compression Streams API or failure during deflate/inflate

## License

See [`LICENSE`](../LICENSE) for details.