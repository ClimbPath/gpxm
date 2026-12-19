<div align="center">

# Case Study: How ClimbPath Uses GPXM

**From large user-uploaded via ferrata GPX tracks to fast binary streaming, map rendering, and client-side GPX downloads**

<p>
  <img alt="GPXM" src="https://img.shields.io/badge/format-GPXM%202.0-2563eb" />
  <img alt="Backend" src="https://img.shields.io/badge/backend-PHP%208.1%2B-777bb4" />
  <img alt="Frontend" src="https://img.shields.io/badge/frontend-JS%20ES%20Module-f7df1e" />
  <img alt="Dependencies" src="https://img.shields.io/badge/dependencies-0-16a34a" />
</p>

</div>

---

## Overview

At **ClimbPath**, we collect user-uploaded `.gpx` tracks for **via ferrata** routes. Raw exports from sports watches and mobile apps often carry extra telemetry we do not need on route pages (heart rate, cadence, power, temperature, vendor tags), making them unnecessarily large.

With **GPXM**, we keep the pipeline simple, fast, and dependency-free:

1. **Server-side conversion (PHP):** When a user uploads a GPX file, `gpxm-php` converts it into a compact `.gpxm` file with sensor data stripped — keeping coordinates (`lat`, `lon`) and elevation (`ele`).
2. **Compact storage:** Only small binary `.gpxm` files are stored on the server.
3. **Binary streaming:** When loading a route page, PHP serves the `.gpxm` file directly as a binary stream.
4. **Client-side handling (JavaScript):** The browser stores the response as a `Blob`, feeds it to `gpxm-js`, and renders the track directly on the map or generates a downloadable `.gpx` file on demand.

---

## Data Flow Architecture

<div align="center">

<table>
  <tr>
    <th align="center">1. Upload (User)</th>
    <th align="center">→</th>
    <th align="center">2. Server (PHP)</th>
    <th align="center">→</th>
    <th align="center">3. Storage</th>
    <th align="center">→</th>
    <th align="center">4. Delivery</th>
    <th align="center">→</th>
    <th align="center">5. Browser (JS)</th>
  </tr>
  <tr>
    <td align="center"><code>ferrata.gpx</code><br/><sub>with sensors</sub></td>
    <td align="center"></td>
    <td align="center"><code>gpxm-php</code><br/><sub>strips sensors,<br/>encodes to v2.0</sub></td>
    <td align="center"></td>
    <td align="center"><code>ferrata.gpxm</code><br/><sub>lat, lon, ele</sub></td>
    <td align="center"></td>
    <td align="center">Binary stream<br/><sub><code>application/octet-stream</code></sub></td>
    <td align="center"></td>
    <td align="center"><code>Blob</code> → <code>gpxm-js</code><br/><sub>map & .gpx download</sub></td>
  </tr>
</table>

</div>

---

## 1. Converting Uploaded GPX on the Server (PHP)

As soon as a user uploads a via ferrata track, the backend encodes it into **GPXM 2.0** using `gpxm-php`. Sensor columns (`hr`, `cad`, `power`, `atemp`) are excluded by default in v2.0, leaving a compact binary payload with route geometry and elevation.

```php
<?php

declare(strict_types=1);

require __DIR__ . '/gpxm-php/autoload.php';

use GPXM\GPXM;

$uploadedGpx = $_FILES['track']['tmp_name'];
$targetGpxm  = __DIR__ . '/storage/ferratas/1042.gpxm';

$gpxm = new GPXM();
$gpxm->encodeV2File($uploadedGpx, $targetGpxm, false);
```

> **Note:** In **GPXM 1.0**, the same sensor removal can be done via the `clean` mode while preserving XML structure. **GPXM 2.0** uses columnar delta encoding for significantly smaller files.

---

## 2. Serving the File as a Binary Stream (PHP)

When a visitor opens a via ferrata page, PHP avoids decoding GPX on the server and simply streams the stored `.gpxm` file directly to the client:

```php
<?php

declare(strict_types=1);

$path = __DIR__ . '/storage/ferratas/1042.gpxm';

if (!is_file($path)) {
    http_response_code(404);
    exit;
}

header('Content-Type: application/octet-stream');
header('Content-Length: ' . filesize($path));
header('Cache-Control: public, max-age=86400');

readfile($path);
```

---

## 3. Reading from `Blob`, Rendering on Map & Downloading `.gpx` (JavaScript)

In the browser, the binary response is saved as a `Blob`, converted to a `Uint8Array`, and handled directly by the zero-dependency ES module `gpxm-js`:

```js
import { GPXM } from './gpxm-js/index.js';

const gpxm = new GPXM();

async function loadFerrataTrack(trackId) {
  const response = await fetch(`/api/ferrata-track.php?id=${encodeURIComponent(trackId)}`);
  if (!response.ok) {
    throw new Error('Failed to load GPXM stream');
  }

  const gpxmBlob = await response.blob();
  const bytes = new Uint8Array(await gpxmBlob.arrayBuffer());

  await gpxm.verify(bytes);

  const geojson = await gpxm.toGeoJson(bytes);
  renderTrackOnMap(geojson);

  return bytes;
}

async function downloadAsGpx(bytes, filename = 'ferrata.gpx') {
  const gpxText = await gpxm.decodeText(bytes);
  const gpxBlob = new Blob([gpxText], { type: 'application/gpx+xml;charset=utf-8' });
  const url = URL.createObjectURL(gpxBlob);

  const link = document.createElement('a');
  link.href = url;
  link.download = filename;
  link.click();

  URL.revokeObjectURL(url);
}
```

---

## Why This Works Well in Practice

| Benefit | Details |
| :--- | :--- |
| **Lower storage & bandwidth** | We store and transfer compact `.gpxm` binaries instead of bloated raw XML files. |
| **No unnecessary telemetry** | Sensor fields (HR, cadence, power, temperature) are stripped on upload, keeping `lat`, `lon`, and `ele`. |
| **Fast map integration** | `gpxm-js` outputs **GeoJSON** (`LineString`) directly without parsing large XML documents in the browser. |
| **Zero-cost GPX downloads** | A valid `.gpx` file is reconstructed locally from the cached `Blob` only when the user clicks download. |
| **Integrity verified** | Every stream is checked for valid header bounds and CRC-32 checksum (`verify`) before use. |

<details>
<summary><strong>Real-world compression benchmark</strong></summary>

From the repository benchmark using a Garmin export (cycling, 102 km / 4:45 h):

| Stage | File Size | Reduction |
| :--- | :--- | :--- |
| Original `.gpx` | 6.19 MB | — |
| GPXM 1.0 (`preserve`) | 512 KB | -91.7% |
| GPXM 2.0 (delta binary) | 56.3 KB | -99.1% |

</details>