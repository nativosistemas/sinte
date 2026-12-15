# Contrato: Sinte Studio en el navegador (018)

Amplía los contratos de las specs [015](../../015-web-wasm/contracts/web.md),
[016](../../016-web-drums/contracts/web.md) y [017](../../017-web-sampler/contracts/web.md). Lo que no se
repite aquí no cambia.

## Sitio generado (`make web` → `target/web/`)

| Archivo | Origen |
|---------|--------|
| `studio/index.html` | `web/studio.html` |
| `studio/sinte-studio-web.js`, `studio/sinte-studio-web_bg.wasm` | `wasm-bindgen --target web` del binario `sinte-studio-web` |
| `studio/icon.png` | `assets/icons/sinte-studio-256.png` |
| `studio/style.css` | `web/style.css` |

La portada (`index.html`) enlaza `studio/`. Como Sinte Sampler, la página añade un
`<input type="file" id="sample-file" hidden>` la primera vez que se pulsa LOAD en una pista SAMPLER.

## Almacenamiento (`localStorage`)

| Clave | Contenido |
|-------|-----------|
| `sinte-studio/projects/<nombre>` | proyecto (mismo JSON y límite que en disco) |
| `sinte-osc/presets/<nombre>` | presets de las pistas SINTE (compartidos con Sinte Osc) |
| `sinte-drums/kits/<nombre>` | kits de las pistas DRUMS (compartidos con Sinte Drums) |
| `sinte-sampler/presets/<nombre>` | presets de las pistas SAMPLER (compartidos con Sinte Sampler) |

## EXPORT

- Requisitos: proyecto guardado (como en escritorio) y con clips.
- Salida: descarga `<proyecto>.wav`, WAV f32 estéreo a 48 kHz, canción + 2 s de cola, semilla fija.
- Nombre: el del proyecto sin espacios a los lados; `/ \ : * ? " < > |` y caracteres de control pasan a
  `_`; vacío ⇒ `sinte-studio.wav`.
- Límite: canción + cola ≤ 300 s; si no, «La canción dura más de 300 s, el máximo para exportar aquí».
- Mensajes de la barra: «Descargado «<archivo>» (<s> s)», «No hay clips que exportar», «El navegador no
  dejó descargar el WAV».

## Artefactos del CI (job `web`)

Nuevo: `sinte-studio-web` = `target/web/studio`.

## Eventos de log

| Evento | Cambio |
|--------|--------|
| `app_started` | `program` = `studio` |
| `preset_store` | uno por prefijo: los tres de presets y `sinte-studio/projects/` |
| `studio_project_saved` | `path` = `navegador` cuando el proyecto vive en `localStorage` |
| `studio_export_started`, `studio_export_finished` | `output` = nombre del archivo descargado |
| `studio_export_failed` | sin cambios |
