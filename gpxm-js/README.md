# GPXM for JavaScript

Pure native ES Module implementation of the GPXM 1.0 binary container format.

- Zero third-party dependencies
- No build step required
- Uses native Web APIs only (`CompressionStream`, `DecompressionStream`, `DataView`, `Uint8Array`, `TextEncoder`, `TextDecoder`)
- Works in modern browsers, Node.js, Deno, and Bun

## Requirements

- An environment supporting ES Modules and Web Compression Streams (`deflate-raw`):
  - Modern browsers (Chrome 103+, Firefox 113+, Safari 16.4+)
  - Node.js 18+
  - Deno / Bun

## Structure

```text
gpxm-js/
├── src/
│   ├── exceptions.js
│   ├── checksum.js
│   ├── header.js
│   ├── encoder.js
│   ├── decoder.js
│   └── gpxm.js
├── index.js
└── README.md
```

## Usage

```js
import { GPXM } from './gpxm-js/index.js';

const gpxm = new GPXM();

const encoded = await gpxm.encode(gpxString);
const header = gpxm.inspect(encoded);
const decodedBytes = await gpxm.decode(encoded);
const decodedText = await gpxm.decodeText(encoded);
```

### Options

You can configure a maximum allowed output size in bytes when creating `GPXM` or `Decoder` (defaults to `64 MiB`):

```js
const gpxm = new GPXM({ maxOutputSize: 32 * 1024 * 1024 });
```

## Security

- Strict validation of input types, magic bytes, version, flags, payload length, and CRC-32 checksum.
- Bounded streaming decompression cancels the stream immediately if output exceeds the header `originalSize` or `maxOutputSize` (protects against decompression bombs).
- Safe `Uint8Array` slicing respecting `byteOffset` and `byteLength`.
- UTF-8 decoding uses `{ fatal: true }` to reject malformed byte sequences.

## Notes

- The standard Web `CompressionStream('deflate-raw')` API does not expose a compression level parameter (`0`–`9`), so the runtime engine's default level is used.
- Files encoded with `gpxm-js` are fully compatible with `gpxm-php` and vice versa.

## Error Handling

All errors extend `GPXMError`:

- `InvalidFormatError`: invalid input type, header, magic bytes, version, flags, payload length, size limit exceeded, or checksum mismatch
- `CompressionError`: missing Web Compression Streams API or failure during deflate/inflate

## License

See [`LICENSE`](../LICENSE) for details.