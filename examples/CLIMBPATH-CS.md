<div align="center">

# Případová studie: Jak ClimbPath používá GPXM

**Od velkých uživatelských GPX záznamů z ferrat k rychlému streamování, zobrazení na mapě a stahování přímo v prohlížeči**

<p>
  <img alt="GPXM" src="https://img.shields.io/badge/formát-GPXM%202.0-2563eb" />
  <img alt="Backend" src="https://img.shields.io/badge/backend-PHP%208.1%2B-777bb4" />
  <img alt="Frontend" src="https://img.shields.io/badge/frontend-JS%20ES%20Module-f7df1e" />
  <img alt="Závislosti" src="https://img.shields.io/badge/závislosti-0-16a34a" />
</p>

</div>

---

## O co jde

Na portálu **ClimbPath** sbíráme od uživatelů nahrané `.gpx` soubory z výstupů na **ferraty**. Originální exporty ze sportovních hodinek a aplikací ale často obsahují spoustu dat, která pro zobrazení trasy nepotřebujeme (tep, kadenci, výkon, teplotu, vendor tagy) a jsou zbytečně velké.

Pomocí **GPXM** jsme celý proces zjednodušili a zrychlili:

1. **Nahrání a vyčištění na serveru (PHP):** Nahraný GPX soubor se pomocí `gpxm-php` převede do kompaktního `.gpxm` bez senzorových dat — zůstávají jen souřadnice (`lat`, `lon`) a nadmořská výška (`ele`).
2. **Úsporné uložení:** Na disku ukládáme jen malé binární soubory.
3. **Binární přenos na klienta:** Při otevření detailu ferraty pošle PHP soubor jako čistý binární stream.
4. **Zpracování v prohlížeči (JavaScript):** Frontend uloží stream jako `Blob`, předá ho knihovně `gpxm-js` a rovnou z něj trasu vykreslí do mapy nebo nabídne uživateli ke stažení jako validní `.gpx`.

---

## Architektura toku dat

<div align="center">

<table>
  <tr>
    <th align="center">1. Upload (uživatel)</th>
    <th align="center">→</th>
    <th align="center">2. Server (PHP)</th>
    <th align="center">→</th>
    <th align="center">3. Úložiště</th>
    <th align="center">→</th>
    <th align="center">4. Přenos</th>
    <th align="center">→</th>
    <th align="center">5. Prohlížeč (JS)</th>
  </tr>
  <tr>
    <td align="center"><code>ferrata.gpx</code><br/><sub>včetně senzorů</sub></td>
    <td align="center"></td>
    <td align="center"><code>gpxm-php</code><br/><sub>odstraní senzory,<br/>převede na v2.0</sub></td>
    <td align="center"></td>
    <td align="center"><code>ferrata.gpxm</code><br/><sub>lat, lon, ele</sub></td>
    <td align="center"></td>
    <td align="center">Binární stream<br/><sub><code>application/octet-stream</code></sub></td>
    <td align="center"></td>
    <td align="center"><code>Blob</code> → <code>gpxm-js</code><br/><sub>mapa & download .gpx</sub></td>
  </tr>
</table>

</div>

---

## 1. Zpracování nahraného GPX na serveru (PHP)

Jakmile uživatel nahraje záznam trasy k ferratě, serverový skript jej převede pomocí `gpxm-php` do **GPXM 2.0**. Senzory (`hr`, `cad`, `power`, `atemp`) se ve v2.0 ve výchozím nastavení vynechávají, takže stačí uložit kompaktní soubor obsahující jen trasu a výškový profil.

```php
<?php

declare(strict_types=1);

require __DIR__ . '/gpxm-php/autoload.php';

use GPXM\GPXM;

$uploadedGpx = $_FILES['track']['tmp_name'];$targetGpxm  = __DIR__ . '/storage/ferratas/1042.gpxm';

$gpxm = new GPXM();$gpxm->encodeV2File($uploadedGpx,$targetGpxm, false);
```

> **Tip:** V **GPXM 1.0** se dá stejného pročištění dosáhnout režimem `clean`, který odstraní senzorové extension tagy a zachová XML strukturu. V **GPXM 2.0** ale díky sloupcovému delta kódování dostaneme ještě výrazně menší soubor.

---

## 2. Odeslání souboru jako binární stream (PHP)

Když si uživatel zobrazí stránku ferraty, PHP nedekóduje GPX na serveru (šetří CPU i přenášená data), ale jen pošle uložený `.gpxm` přímo jako binární stream:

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

## 3. Načtení do `Blob`, mapa i stažení `.gpx` (JavaScript)

V prohlížeči se stažený binární stream uloží jako `Blob`, převede na `Uint8Array` a zpracuje přímo pomocí bez-závislostního ES modulu `gpxm-js`:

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

## Proč to v praxi funguje

| Přínos | Popis |
| :--- | :--- |
| **Menší úložiště i přenosy** | Ukládáme a posíláme jen malý komprimovaný `.gpxm` místo velkých syrových XML souborů. |
| **Žádná zbytečná data** | Senzorové údaje (tep, kadence, výkon, teplota) jsou odstraněny hned při nahrání — na mapě zůstávají čistě `lat`, `lon` a `ele`. |
| **Rychlé vykreslení na mapě** | `gpxm-js` vrací přímo **GeoJSON** (`LineString`), bez parsování obřího XML na klientu. |
| **Stahování GPX bez zátěže serveru** | Validní `.gpx` pro hodinky nebo navigaci si prohlížeč vygeneruje z uloženého `Blob` až ve chvíli, kdy na něj uživatel klikne. |
| **Ověřená integrita** | Každý stream před použitím projde kontrolou hlavičky a CRC-32 (`verify`). |

<details>
<summary><strong>Ukázka rozdílu velikosti v praxi</strong></summary>

Na delším reálném exportu z Garminu (cyklistika, 102 km / 4:45 h) v hlavním benchmarku repozitáře:

| Fáze | Velikost | Úspora |
| :--- | :--- | :--- |
| Originální `.gpx` | 6.19 MB | — |
| GPXM 1.0 (`preserve`) | 512 KB | -91.7 % |
| GPXM 2.0 (delta binary) | 56.3 KB | -99.1 % |

</details>