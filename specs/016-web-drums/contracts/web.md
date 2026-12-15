# Contrato: Sinte Drums en el navegador (016)

Amplía el [contrato de la spec 015](../../015-web-wasm/contracts/web.md). Lo que no se repite aquí no
cambia (audio, MIDI, ids de la página, eventos de log).

## Sitio generado (`make web` → `target/web/`)

| Archivo | Origen |
|---------|--------|
| `index.html` | `web/index.html` (portada con la lista de programas) |
| `style.css` | `web/style.css` |
| `osc/index.html` | `web/osc.html` |
| `osc/sinte-osc-web.js`, `osc/sinte-osc-web_bg.wasm` | `wasm-bindgen --target web` del binario `sinte-osc-web` |
| `osc/icon.png` | `assets/icons/sinte-osc-256.png` |
| `drums/index.html` | `web/drums.html` |
| `drums/sinte-drums-web.js`, `drums/sinte-drums-web_bg.wasm` | `wasm-bindgen --target web` del binario `sinte-drums-web` |
| `drums/icon.png` | `assets/icons/sinte-drums-256.png` |
| `<programa>/style.css` | `web/style.css` (copia, para que cada carpeta funcione sola) |

Las páginas de programa tienen los mismos ids que en la spec 015 (`sinte`, `cover`, `start`, `status`)
y un enlace a la portada (`../`).

## Kits propios de Sinte Drums

- Almacenamiento: `window.localStorage`.
- Clave: `sinte-drums/kits/<nombre>`; `<nombre>` cumple la misma validación que en disco (spec 005).
- Valor: el mismo JSON del formato de kit (spec 009), como máximo `MAX_PRESET_BYTES` (64 KiB).
- Claves con otro prefijo (por ejemplo los presets de Sinte Osc) o nombre no válido se ignoran al listar.
- Sin `localStorage`: solo kits de fábrica; guardar muestra el error.

## Artefactos del CI (job `web`)

| Artefacto | Contenido |
|-----------|-----------|
| `sinte-web` | el sitio entero (`target/web`) |
| `sinte-osc-web` | `target/web/osc` |
| `sinte-drums-web` | `target/web/drums` |

## Eventos de log

| Evento | Cambio |
|--------|--------|
| `app_started` | campo nuevo `program` = `osc` \| `drums` |
| `preset_store` | campo nuevo `prefix` = prefijo de las claves (`sinte-osc/presets/`, `sinte-drums/kits/`) |
