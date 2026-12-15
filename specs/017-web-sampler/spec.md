# Feature Specification: Sinte Sampler en el navegador (017)

**Feature**: `017-web-sampler` · **Creada**: 2026-12-15 · **Estado**: implementada (primera versión)

**Entrada**: pedido del usuario: «¿Hay que hacer un CI de GitHub de WebAssembly? Y realizar los otros
software». Después de Sinte Osc (spec 015) y Sinte Drums (spec 016), esta spec lleva Sinte Sampler
(spec 014) al navegador. Sinte Studio tiene su propia spec después.

## Contexto

Sinte Sampler toca un WAV con el teclado: el usuario elige el archivo con el botón LOAD (diálogo
nativo) o lo suelta en la ventana, y sus presets guardan la **ruta** del sample. El motor (`Sampler`)
vive en `sinte-core` y el panel (`SamplerApp`) en `sinte-gui`; el `SampleLoader` de `sinte-preset` lee
los archivos en un hilo propio.

En el navegador nada de eso existe tal cual: no hay rutas de archivo, ni diálogo síncrono, ni hilos.
El navegador sí deja leer un archivo que el usuario elige o suelta (API de archivos), de forma
asíncrona.

## Clarifications

### Session 2026-12-15

- Q: ¿Dónde se guardan los WAV del usuario? → A: solo en memoria, durante la sesión (los últimos
  `BROWSER_SAMPLE_SLOTS` = 4). No se guardan en el navegador: un WAV puede ocupar hasta 64 MiB y
  `localStorage` no llega a 10 MiB; IndexedDB queda para otra spec.
- Q: ¿Qué guarda un preset propio? → A: los parámetros y el **nombre** del sample
  (`{"browser": "<nombre>"}`), nunca la ruta (no la hay) ni los datos.
- Q: ¿Qué pasa al cargar un preset cuyo sample no está en la sesión? → A: lo mismo que en escritorio
  cuando falta el archivo (FR-1463): los parámetros se aplican, el sampler queda en silencio y el panel
  muestra que falta el sample, con su nombre. Al volver a cargar ese WAV suena.
- Q: ¿Icono? → A: el de Sinte, como la ventana de escritorio de Sinte Sampler (aún no tiene propio).

## Escenarios de usuario y pruebas *(obligatorio)*

### Historia 1 - Tocar un sample en el navegador (Prioridad: P1)

Como músico, quiero abrir Sinte Sampler en una página, cargar un WAV mío y tocarlo con el teclado.

**Prueba independiente**: `make web`, servir `target/web`, abrir `sampler/`, pulsar «Empezar», pulsar
LOAD, elegir un WAV y tocar `A S D F…`.

**Escenarios de aceptación**:

1. **Dado** que abro la portada del sitio, **entonces** veo Sinte Sampler junto a Sinte Osc y Sinte Drums.
2. **Dado** que pulso «Empezar», **entonces** se abre el mismo panel que en escritorio con el preset
   «Init» y su sample de fábrica, y el teclado lo hace sonar.
3. **Dado** el panel abierto, **cuando** pulso LOAD, **entonces** se abre el selector de archivos del
   navegador; al elegir un WAV válido, el panel muestra su nombre y su forma de onda y el teclado lo toca.
4. **Dado** el panel abierto, **cuando** suelto un WAV sobre él, **entonces** se carga igual que con LOAD.
5. **Dado** un archivo que no es un WAV, o un WAV demasiado grande o largo, **entonces** el panel muestra
   el mismo error que en escritorio y sigue sonando el sample anterior.

### Historia 2 - Presets con samples del navegador (Prioridad: P2)

**Escenarios de aceptación**:

1. **Dado** un WAV cargado, **cuando** guardo un preset, **entonces** el preset recuerda el nombre del
   sample y aparece en la lista tras recargar la página.
2. **Dado** que recargo la página y cargo ese preset, **entonces** los parámetros se aplican y el panel
   indica que falta el sample; al cargar de nuevo ese WAV, suena con los parámetros del preset.
3. **Dado** los presets de fábrica, **entonces** suenan siempre (sus samples van dentro del programa).

### Historia 3 - Tocar con MIDI (Prioridad: P2)

Igual que en Sinte Osc (spec 015, FR-1505): todas las entradas Web MIDI tocan el sampler.

### Casos límite

- Sin WebGL, sin Web Audio, sin WebAssembly o desde `file://`: igual que Sinte Osc (spec 015).
- Se cancela el selector de archivos: no cambia nada.
- El navegador no puede leer el archivo: error de lectura en el panel, sigue el sample anterior.
- Un archivo de más de 64 MiB no se llega a leer (se rechaza por su tamaño).
- Se cargan más de 4 WAV: el más antiguo deja de estar en la sesión.
- Un preset del navegador abierto en escritorio (o al revés, un preset con ruta en el navegador):
  sample que falta (FR-1463), sin errores.

## Requisitos *(obligatorio)*

### Requisitos funcionales

- **FR-1701**: Sinte Sampler DEBE compilar para `wasm32-unknown-unknown` (binario `sinte-sampler-web`) y
  correr como sitio estático en los mismos navegadores que Sinte Osc, en la carpeta `sampler/`.
- **FR-1702**: el panel DEBE ser el mismo de escritorio (`SamplerApp`); al empezar suena el preset de
  fábrica «Init», como en escritorio.
- **FR-1703**: LOAD DEBE abrir el selector de archivos del navegador (WAV) y soltar un archivo sobre el
  panel DEBE cargarlo; el archivo se lee con la API de archivos y se valida con las mismas reglas y
  errores que un archivo de disco (spec 014).
- **FR-1704**: un archivo de más de `MAX_SAMPLE_FILE_BYTES` NO DEBE leerse entero: se rechaza por su
  tamaño antes de leerlo.
- **FR-1705**: los WAV del usuario se guardan solo en memoria durante la sesión (como máximo
  `BROWSER_SAMPLE_SLOTS`) con su nombre de archivo saneado (sin carpetas ni caracteres de control, como
  máximo `MAX_BROWSER_SAMPLE_NAME_BYTES`). Los datos del WAV no salen del equipo.
- **FR-1706**: el formato de preset del sampler DEBE admitir `{"browser": "<nombre>"}` y rechazar un
  nombre no válido; cargarlo fuera de la sesión que tiene ese sample da sample que falta (FR-1463).
- **FR-1707**: los presets propios DEBEN guardarse en `localStorage` bajo `sinte-sampler/presets/<nombre>`,
  con el mismo formato, validación y límite que en disco, separados de los de Osc y Drums.
- **FR-1708**: el job `web` del CI DEBE construir y comprobar con clippy el binario nuevo y publicar el
  artefacto `sinte-sampler-web`.
- **FR-1709**: los programas de escritorio y el plugin NO DEBEN cambiar de comportamiento. Cambios
  permitidos fuera de `sinte-web`: `SampleRef::Browser` y `SampleLoader::load_bytes`/`fail_browser`/
  `mark_loading` en `sinte-preset`; el gancho opcional `BrowserFiles` y `set_midi_port` en el panel
  (`None` en escritorio, plugin y Studio).
- **FR-1710**: el callback de audio DEBE cumplir el Principio I; los samples retirados por el motor se
  liberan fuera de él (cada frame del panel, ya que en el navegador no hay hilo del cargador).

### Fuera de alcance

- Guardar los WAV en el navegador (IndexedDB) o exportar el preset con su sample.
- Grabar audio del micrófono.
- Sinte Studio en el navegador (spec propia, después).
- Plugin CLAP/VST3, `AudioWorklet`, PWA y móviles (como en la spec 015).

## Criterios de éxito *(obligatorio)*

- **SC-1701**: `make web` genera además `sampler/`; servida estáticamente, Sinte Sampler suena con
  «Init» tras el clic y carga un WAV del usuario con LOAD o soltándolo.
- **SC-1702**: `make fmt lint test` sigue en verde y las pruebas existentes no cambian.
- **SC-1703**: el job `web` del CI pasa y publica `sinte-sampler-web`.
- **SC-1704**: los builds nativos no ganan dependencias nuevas de terceros (solo `web-time`, que ya
  estaba en el workspace, pasa a `sinte-preset`).
