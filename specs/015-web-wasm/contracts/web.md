# Contrato: Sinte Osc en el navegador (015)

## Sitio generado (`make web` → `target/web/`)

| Archivo | Origen |
|---------|--------|
| `index.html` | `web/index.html` |
| `sinte-osc-web.js` | `wasm-bindgen --target web` (módulo ES) |
| `sinte-osc-web_bg.wasm` | `cargo build --release --target wasm32-unknown-unknown -p sinte-web` |
| `icon.png` | `assets/icons/sinte-osc-256.png` |

Se sirve como archivos estáticos (cualquier servidor HTTP; no funciona desde `file://`). No necesita
cabeceras especiales (sin COOP/COEP).

## Página (`web/index.html`)

Elementos que el programa busca por id:

| id | Elemento | Uso |
|----|----------|-----|
| `sinte` | `<canvas>` | lienzo del panel `egui` |
| `cover` | `<div>` | portada; se oculta al arrancar y vuelve si no hay WebGL |
| `start` | `<button>` | desactivado con «Cargando…» hasta que carga el `.wasm`; luego «Empezar» |
| `status` | `<p role="status">` | mensajes de error para la persona |

Si falta el botón o el lienzo, el programa lo dice en `status` y no arranca.

## Audio

- Petición: `StreamRequest::WEB` = 2 canales, 48 000 Hz, búfer fijo de 1024 frames.
- Cabecera: `<dispositivo> · <frecuencia> Hz`, o «Sin audio» si la salida no se pudo abrir.

## MIDI

- `requestMIDIAccess({ sysex: false })` dentro del clic de «Empezar».
- Todas las entradas tocan el sinte; los cambios de dispositivos se aplican sin recargar.
- Cabecera: ninguna entrada ⇒ sin MIDI; una ⇒ su nombre; varias ⇒ `<primera> (+N)`.
- Solo se usan mensajes de nota y control que `parse_midi` ya admite en escritorio.

## Presets propios

- Almacenamiento: `window.localStorage`.
- Clave: `sinte-osc/presets/<nombre>`; `<nombre>` cumple la misma validación que en disco (spec 005).
- Valor: el mismo JSON del formato de preset (spec 005), como máximo `MAX_PRESET_BYTES` (64 KiB).
- Claves con otro prefijo o nombre no válido se ignoran al listar.
- Al cargar, manda el nombre de la clave (igual que el nombre del archivo en disco).
- Sin `localStorage` (bloqueado o no disponible): solo presets de fábrica; guardar muestra el error.

## Eventos de log

Los de escritorio ([spec 001](../../001-single-oscillator-synth/contracts/logging-events.md)) con
`command = "web"` en `app_started`, más:

| Evento | Nivel | Campos | Cuándo |
|--------|-------|--------|--------|
| `preset_store` | INFO | `store = "localStorage"` | la biblioteca de presets usa el almacenamiento del navegador |
| `gui_unavailable` | ERROR | `reason` | `eframe` no pudo arrancar (sin WebGL) |

Reutilizados con el mismo significado: `audio_stream_started`, `audio_unavailable`, `midi_connected`
(campo `ports` = número de entradas), `midi_unavailable`, `preset_dir_unavailable`.
Todos van a la consola del navegador; ERROR → `console.error`, WARN → `console.warn`, resto → `console.log`.
