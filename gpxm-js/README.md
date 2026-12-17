# GPXM for JavaScript

Pure native ES Module implementation of the GPXM 1.0 binary container format.

- Zero third-party dependencies
- No build step required
- Uses native Web APIs only (`CompressionStream`, `DecompressionStream`, `DataView`, `Uint8Array`, `TextEncoder`, `TextDecoder`, `DOMParser`, `XMLSerializer`)
- Works in modern browsers, Node.js, Deno, and Bun
- Optional namespace-aware GPX cleaning before compression

## Requirements

- An environment supporting ES Modules and Web Compression Streams (`deflate-raw`):
  - Modern browsers (Chrome 103+, Firefox 113+, Safari 16.4+)
  - Node.js 18+
  - Deno / Bun
- `DOMParser` and `XMLSerializer` APIs (required only when cleaning modes are used)

## Structure

```text
gpxm-js/
├── src/
│   ├── exceptions.js
│   ├── checksum.js
│   ├── header.js
│   ├── options.js
│   ├── cleaner.js
│   ├── encoder.js
│   ├── decoder.js
│   └── gpxm.js
├── index.js
└── README.md
```

## Cleaning Modes

By default, GPXM runs in `preserve` mode and compresses the original GPX bytes without parsing XML. When cleaning is enabled, filtering inspects XML namespaces and element structure rather than tag names alone (supporting GPX 1.0/1.1, Garmin `TrackPointExtension` v1/v2, `PowerExtension` v1, `GpxExtensions` v3, and Cluetrust `gpxdata`). Empty wrapper elements (such as `<gpxtpx:TrackPointExtension>` and `<extensions>`) are removed automatically after filtering.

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

### Decoder Options

You can configure a maximum allowed output size in bytes when creating `GPXM` or `Decoder` (defaults to `64 MiB`):

```js
const gpxm = new GPXM({ maxOutputSize: 32 * 1024 * 1024 });
```

### Cleaning with `Options`

```js
import { GPXM, Options } from './gpxm-js/index.js';

const gpxm = new GPXM();

const preserved = await gpxm.encode(gpxString, Options.preserve());
const cleaned = await gpxm.encode(gpxString, Options.clean());
const stripped = await gpxm.encode(gpxString, Options.stripExtensions());

const custom = new Options();
custom.clean = true;
custom.removeHeartRate = true;
custom.removeCadence = true;
custom.removePower = true;
custom.removeTemperature = true;
custom.removeSensors = false;
custom.removeVendorMetadata = true;

const customEncoded = await gpxm.encode(gpxString, custom);
```

## Security

- Strict validation of input types, magic bytes, version, flags, payload length, and CRC-32 checksum.
- Bounded streaming decompression cancels the stream immediately if output exceeds the header `originalSize` or `maxOutputSize` (protects against decompression bombs).
- Safe `Uint8Array` slicing respecting `byteOffset` and `byteLength`.
- UTF-8 decoding uses `{ fatal: true }` to reject malformed byte sequences.

## Notes

- The standard Web `CompressionStream('deflate-raw')` API does not expose a compression level parameter (`0`–`9`), so the runtime engine's default level is used.
- Files encoded with `gpxm-js` are compatible with `gpxm-php`, `gpxm-py`, and `gpxm-dart` and vice versa.

## Error Handling

All errors extend `GPXMError`:

- `InvalidFormatError`: invalid input type, header, magic bytes, version, flags, payload length, size limit exceeded, checksum mismatch, missing `DOMParser`/`XMLSerializer` APIs during cleaning, or XML parsing error
- `CompressionError`: missing Web Compression Streams API or failure during deflate/inflate

## License

See [`LICENSE`](../LICENSE) for details.