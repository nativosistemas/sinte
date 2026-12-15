# Contrato: Sinte Sampler en el navegador (017)

Amplía los contratos de las specs [015](../../015-web-wasm/contracts/web.md) y
[016](../../016-web-drums/contracts/web.md). Lo que no se repite aquí no cambia.

## Sitio generado (`make web` → `target/web/`)

| Archivo | Origen |
|---------|--------|
| `sampler/index.html` | `web/sampler.html` |
| `sampler/sinte-sampler-web.js`, `sampler/sinte-sampler-web_bg.wasm` | `wasm-bindgen --target web` del binario `sinte-sampler-web` |
| `sampler/icon.png` | `assets/icons/sinte-osc-256.png` (el de Sinte, como en escritorio) |
| `sampler/style.css` | `web/style.css` |

La página añade en tiempo de ejecución un `<input type="file" id="sample-file" hidden>` al `body`.

## Samples del usuario

- Entrada: botón LOAD (selector de archivos, `accept=".wav,.WAV,audio/wav,audio/x-wav,audio/wave"`) o
  archivo soltado sobre el panel.
- Antes de leer: `File.size` ≤ `MAX_SAMPLE_FILE_BYTES` (64 MiB); si no, error «demasiado grande».
- Validación: la misma que un archivo de disco (spec 014: formato, 60 s, frecuencia, valores finitos).
- Nombre: el del archivo, sin carpetas ni caracteres de control, como máximo 255 bytes; vacío ⇒
  `sample.wav`.
- Vida: solo en memoria durante la sesión, como máximo 4 (el más antiguo sale).

## Preset del sampler

`"sample"` admite además `{"browser": "<nombre>"}`. El nombre debe ser no vacío, sin `/`, `\` ni
caracteres de control y de como máximo 255 bytes; si no, el preset es inválido. Fuera de la sesión que
tiene ese sample, cargarlo da «sample que falta» (FR-1463).

Presets propios: `localStorage`, clave `sinte-sampler/presets/<nombre>`.

## Artefactos del CI (job `web`)

Nuevo: `sinte-sampler-web` = `target/web/sampler`.

## Eventos de log

| Evento | Cambio |
|--------|--------|
| `app_started` | `program` = `sampler` |
| `preset_store` | `prefix` = `sinte-sampler/presets/` |
| `sample_loaded`, `sample_rejected`, `sample_missing` | sin cambios; `name` es el nombre saneado |
| `file_picker_unavailable` (WARN, nuevo) | la página no deja crear el selector de archivos |
