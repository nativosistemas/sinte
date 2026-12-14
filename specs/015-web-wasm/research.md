# Research: Sinte Osc en el navegador (015)

Cada decisión: **Decisión** · **Por qué** · **Alternativas descartadas**.

## R0. Qué compila hoy para `wasm32`

- **Hallazgo** (`cargo build --target wasm32-unknown-unknown`, 2026-12-14):
  - `sinte-core` y `sinte-preset`: compilan sin cambios.
  - `sinte-gui`: compila salvo las partes nativas de `eframe` (`run_native`, iconos de ventana,
    `ViewportBuilder::with_min_inner_size`) y `rfd::FileDialog` del sampler.
  - `sinte-audio`: compila con `cpal` en modo web, pero `std::time::Instant::now()` entra en pánico en
    `wasm32-unknown-unknown`, y `midir` pide SysEx y abre puertos de forma asíncrona.
  - `sinte-app` (CLI, hilos, archivos) y `sinte-plugin` (CLAP/VST3): no tienen sentido en el navegador.
- **Conclusión**: es viable; hace falta una raíz de composición propia y tres adaptaciones pequeñas
  (GUI, tiempo, almacenamiento de presets).

## R1. Un crate nuevo `sinte-web` y dependencias solo para `wasm32`

- **Decisión**: crate `sinte-web` con un binario `sinte-osc-web`. Todo lo de navegador va en
  `[target.'cfg(target_arch = "wasm32")'.dependencies]`; en nativo, `main` solo explica cómo construirlo
  y la parte pura (`lib.rs`) se prueba con `cargo test`.
- **Por qué**: los builds nativos y el plugin no ganan dependencias (FR-1510), y `make test` sigue
  compilando todo el workspace en nativo sin un destino extra.
- **Dependencias directas nuevas** (todas ya estaban en `Cargo.lock` por `eframe`/`winit`/`cpal`;
  licencias MIT/Apache-2.0, permitidas por `deny.toml`):
  - `wasm-bindgen` 0.2.130: puente Rust ↔ JavaScript (lo exige `eframe` en la web).
  - `wasm-bindgen-futures` 0.4: `spawn_local` y `JsFuture` para `WebRunner::start` y
    `requestMIDIAccess`.
  - `js-sys` 0.3: tipos `Promise` y `Function`.
  - `web-sys` 0.3: DOM, `Storage`, Web MIDI y consola, con solo las features usadas.
  - `web-time` 1.1: `Instant`/`SystemTime` que funcionan en `wasm32` y son `std` en nativo.
  - Crate nuevo en el árbol: `futures-channel` 0.3 (lo añade la feature `wasm-bindgen` de `cpal`).
- **Alternativas**: un `cfg` dentro de `sinte-app` (arrastra `clap`, `midir`, `hound` e hilos);
  exportaciones `#[wasm_bindgen(start)]` (generan `unsafe` en la macro y obligarían a una excepción del
  Principio III; `fn main` en un binario hace lo mismo sin ella).

## R2. Herramienta de build: `wasm-bindgen-cli`, sin `trunk`

- **Decisión**: `scripts/build-web.sh` = `cargo build --release --locked --target wasm32-unknown-unknown`
  + `wasm-bindgen --target web --no-typescript`, y copia `web/index.html` y el icono. El script comprueba
  que la versión de la CLI sea la misma que la de `wasm-bindgen` en `Cargo.lock`. `make web` lo llama.
- **Por qué**: una sola herramienta, la oficial, con versión fijada por el lock; el resultado es un
  sitio estático de 4 archivos que cualquier servidor sirve.
- **Alternativas**: `trunk` (otro servidor/empaquetador y su configuración; más de lo que hace falta);
  `wasm-pack` (orientado a librerías npm, poco mantenido).

## R3. Audio: Web Audio de `cpal`, búfer fijo de 1024 frames

- **Decisión**: feature `web` de `sinte-audio` = `cpal/wasm-bindgen`. `start_output_requested` acepta un
  `StreamRequest`; la web usa `StreamRequest::WEB` = 2 canales, 48 000 Hz, `BufferSize::Fixed(1024)`
  (`WEB_AUDIO_CHANNELS`, `WEB_AUDIO_SAMPLE_RATE_HZ`, `WEB_AUDIO_BUFFER_FRAMES`). Escritorio sigue con
  `StreamRequest::default()` (la configuración del dispositivo).
- **Por qué**: el backend de `cpal` crea el `AudioContext` con la frecuencia pedida y alterna dos
  `AudioBufferSourceNode`. Su búfer por defecto (2048) da ≈43 ms; 1024 (≈21 ms) responde mejor al
  teclado y sigue siendo holgado para el hilo principal. 48 kHz es la frecuencia habitual de las
  tarjetas y evita remuestreo del navegador.
- **Alternativas**: `AudioWorklet` (audio en su propio hilo): necesita `SharedArrayBuffer`, cabeceras
  COOP/COEP en el servidor y Rust nightly (`-Z build-std` con `atomics`); fuera de alcance. Búfer de 512:
  más riesgo de cortes cuando la página está ocupada.

## R4. Arranque con un clic

- **Decisión**: la página muestra una portada con «Empezar». El clic crea motor, audio, MIDI y panel en
  el mismo gesto; antes del clic el botón dice «Cargando…» y está desactivado.
- **Por qué**: Chrome, Firefox y Safari no dejan sonar un `AudioContext` creado sin gesto del usuario
  (política de reproducción automática). `cpal` llama a `resume()` al empezar a sonar.
- **Alternativas**: arrancar el panel antes y reanudar el audio en el primer clic sobre el lienzo
  (dos estados más y el primer clic sobre una tecla se perdería).

## R5. Tiempo en `wasm32`

- **Decisión**: `sinte-audio` usa `web_time::Instant`; la semilla usa `web_time::SystemTime`.
- **Por qué**: en `wasm32-unknown-unknown`, `std::time::Instant::now()` y `SystemTime::now()` entran en
  pánico. `web-time` reexporta `std::time` en nativo, así que escritorio no cambia.
- **Alternativas**: `instant` (sin mantenimiento); `js_sys::Date::now()` con un cast `f64 → u64` (fuera
  de los archivos donde se permiten casts).

## R6. Web MIDI propio en lugar de `midir`

- **Decisión**: `navigator.requestMIDIAccess({ sysex: false })` con `web-sys`. Un único manejador
  `onmidimessage` para todas las entradas, que traduce con `sinte_core::parse_midi` y envía a una cola
  `rtrb` propia (un productor, como en escritorio). `onstatechange` vuelve a enganchar las entradas y
  actualiza la lista de nombres que muestra la cabecera.
- **Por qué**: `midir` pide SysEx (más permisos y un aviso más alarmante) y abre un puerto concreto de
  forma asíncrona tras inicializarse; en la web es más simple y más seguro escuchar todas las entradas.
- **Alternativas**: `midir` con su backend web (permiso SysEx); no tener MIDI en la web.

## R7. Presets propios en el navegador

- **Decisión**: trait `TextStore { keys, get, set }` en `sinte-preset` y una variante de
  `PresetLibraryOf` sobre un almacenamiento (`in_store(store, prefijo)`), además de la de carpeta.
  `LocalStorage` implementa `TextStore` en `sinte-web`. Clave: `sinte-osc/presets/<nombre>`.
  `PresetLibrary::dir()` pasa a devolver `Option<&Path>` y `save()` ya no devuelve la ruta.
- **Por qué**: se reutilizan el formato, la validación de nombres, el límite de 64 KiB y el parser
  (Principio III: lo guardado en el navegador también es entrada no confiable). El panel no cambia.
  `MemoryTextStore` permite probarlo en nativo.
- **Alternativas**: IndexedDB (asíncrono, más complejo para unos pocos KiB); un sistema de archivos
  virtual (OPFS: asíncrono y con menos soporte).

## R8. Logs en la consola del navegador

- **Decisión**: `tracing-subscriber` `fmt` sin hora (no hay reloj de sistema), sin ANSI, con un
  `MakeWriter` que manda cada línea a `console.error/warn/log` según el nivel. Gancho de pánico que
  escribe en `console.error`.
- **Por qué**: mismos eventos con nombre estable que en escritorio, visibles en las herramientas del
  navegador. Sin dependencias nuevas (`console_error_panic_hook`, `tracing-wasm`).

## R9. Sin hilo de monitor

- **Decisión**: la web no arranca el hilo `monitor` de escritorio.
- **Por qué**: `wasm32-unknown-unknown` no tiene `std::thread`. El panel ya muestra la carga y los
  xruns leyendo `EngineMetrics` directamente.

## R10. Partes nativas de `sinte-gui`

- **Decisión**: los `run_*`, iconos de ventana y tamaños mínimos de ventana quedan bajo
  `#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]`; `pick_wav` del sampler devuelve
  `None` en `wasm32` (el sampler no está en la web). Se añade `SinteApp::set_midi_port` para que la
  cabecera siga a las entradas MIDI que aparecen después de abrir el panel.
- **Por qué**: cambios mínimos sin efecto en escritorio.

## R11. CI

- **Decisión**: job `web` en Ubuntu: toolchain con target `wasm32-unknown-unknown`, `taiki-e/install-action`
  con `wasm-bindgen@<versión del lock>`, `cargo clippy` para `wasm32` de `sinte-web`, `scripts/build-web.sh`
  y subida de `target/web` como artefacto `sinte-osc-web`.
- **Por qué**: detecta en cada PR cualquier cambio que rompa la versión web y deja el sitio listo para
  descargar y probar.
- **Nota**: `cargo clippy --target wasm32 --all-targets` no se usa porque las dependencias de desarrollo
  (`proptest` → `getrandom`) no compilan para `wasm32-unknown-unknown`; los tests corren en nativo.
