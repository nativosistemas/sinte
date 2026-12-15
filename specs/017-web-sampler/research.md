# Research: Sinte Sampler en el navegador (017)

Cada decisión: **Decisión** · **Por qué** · **Alternativas descartadas**.

## R0. Qué falta para el sampler en `wasm32`

- **Hallazgo**: `Sampler`, `SamplerApp` y el formato de presets compilan para `wasm32`. Faltan tres
  cosas: (1) no hay rutas de archivo, así que LOAD (`rfd`) y lo soltado (`DroppedFile::path`) no sirven;
  (2) `SampleLoader` usa un hilo, que en `wasm32-unknown-unknown` no arranca (cae en carga en línea,
  ya previsto) y `std::time::Instant`, que en `wasm32` entra en pánico; (3) sin hilo, nadie vacía la cola
  de samples retirados.

## R1. Samples del usuario: en memoria, por nombre

- **Decisión**: `SampleRef::Browser(nombre)`; el cargador guarda los últimos 4 samples leídos en la
  sesión. El preset guarda `{"browser": nombre}`.
- **Por qué**: el navegador no da rutas; el nombre es lo único estable que el usuario reconoce. Guardar el
  sample en `localStorage` no cabe (límite ~5–10 MiB frente a 64 MiB por sample).
- **Alternativas descartadas**: IndexedDB (otra API asíncrona, cuota, limpieza: otra spec);
  incrustar el WAV en el preset (rompe el límite de 64 KiB de presets); guardar `Path(nombre)` (en
  escritorio buscaría ese nombre en la carpeta actual).

## R2. `web-time` en `sinte-preset`

- **Decisión**: `sinte-preset` depende de `web-time` (ya en el workspace desde la spec 015) y el cargador
  mide la duración de la carga con `web_time::Instant`.
- **Por qué**: `std::time::Instant::now()` entra en pánico en `wasm32-unknown-unknown`; `web-time`
  re-exporta `std::time` en nativo (sin cambios en escritorio) y usa `performance.now()` en el navegador.
  Cumple la regla de CLAUDE.md para código que compila para `wasm32`.
- **Alternativas descartadas**: quitar la medida (pierde el campo `ms` del log `sample_loaded`);
  `cfg` en el cargador (duplica código).

## R3. Leer el archivo en el navegador

- **Decisión**: LOAD crea (una vez) un `<input type="file" accept=".wav…" hidden>` en el `body` y llama a
  `click()` dentro del clic del usuario; `change` lee `File.arrayBuffer()` y llama a `load_bytes`. Antes
  de leer se comprueba `File.size` con `browser_file_fits` (mismo límite que en disco). Lo soltado se lee
  con `DroppedFile::bytes_async` de egui.
- **Por qué**: es la única forma estándar de elegir un archivo; leerlo entero antes de comprobar el
  tamaño podría llenar la memoria del navegador.
- **Alternativas descartadas**: `showOpenFilePicker` (no existe en Firefox ni Safari); un `<input>`
  fuera del DOM (Safari no siempre abre el selector).

## R4. Gancho en el panel

- **Decisión**: trait `BrowserFiles: Send { pick, dropped }` en `sinte-gui`, opcional en
  `SamplerContext`.
- **Por qué**: el panel no conoce el navegador (sigue compilando igual en escritorio y plugin) y la
  lectura asíncrona vive en la raíz web.
- **Alternativas descartadas**: `cfg(target_arch = "wasm32")` en el panel con `web-sys` (añadiría
  dependencias de navegador a `sinte-gui`).

## R5. Sin hilo del cargador

- **Decisión**: `SamplerPanel` envuelve `SamplerApp` y llama a `SampleLoader::service()` en cada frame.
- **Por qué**: `service()` ya existe para eso (vaciar la cola de retiro y reintentar el swap pendiente);
  en escritorio lo hace el hilo.
