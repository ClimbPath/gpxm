/**
 * GPXM for JavaScript (ES Module)
 *
 * Compact binary container format for GPX files supporting
 * GPXM 1.0 (lossless raw XML) and GPXM 2.0 (columnar delta-encoded binary).
 *
 * Features:
 * - Zero dependencies (native Web Streams deflate-raw, DataView, BigInt)
 * - Automatic version detection on decode and v1.0 -> v2.0 upgrade
 * - Integrity verification (header bounds, payload length, CRC-32)
 * - Direct exports: GeoJSON, Encoded Polyline, CSV
 *
 * @version 2.0.0
 * @license See LICENSE file in the repository root.
 * @see specification/GPXM-1_0.md
 * @see specification/GPXM-2_0.md
 */
export { crc32 } from './src/checksum.js';
export { Cleaner } from './src/cleaner.js';
export { DEFAULT_MAX_OUTPUT_SIZE, Decoder } from './src/decoder.js';
export { DeltaCodec } from './src/delta-codec.js';
export { Encoder } from './src/encoder.js';
export { CompressionError, GPXMError, InvalidFormatError } from './src/exceptions.js';
export { Exporter } from './src/exporter.js';
export { GPXM } from './src/gpxm.js';
export {
  FLAG_DELTA,
  FLAG_ELE,
  FLAG_SENSORS,
  FLAG_TIME,
  HEADER_FLAGS,
  HEADER_MAGIC,
  HEADER_SIZE,
  HEADER_VERSION,
  HEADER_VERSION_1,
  HEADER_VERSION_2,
  Header,
  MAX_UINT32,
} from './src/header.js';
export { Options } from './src/options.js';