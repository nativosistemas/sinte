# Research: Sinte Studio en el navegador (018)

Cada decisión: **Decisión** · **Por qué** · **Alternativas descartadas**.

## R0. Qué falta para el estudio en `wasm32`

- **Hallazgo**: `StudioEngine`, `StudioApp` y el formato de proyectos compilan para `wasm32`. Faltan:
  (1) `ProjectLibrary` solo conoce directorios; (2) EXPORT escribe un archivo junto al proyecto, con un
  render que vive en `sinte-app` (que no compila para el navegador), desde un hilo; (3) los editores
  SAMPLER incrustados no tienen el acceso a archivos del navegador; (4) ocho cargadores sin hilo que
  nadie atiende.

## R1. Proyectos en un almacén de texto

- **Decisión**: `ProjectLibrary` con la misma idea que `PresetLibraryOf` (spec 015): `Dir` o `Store`
  (`TextStore` + prefijo). En el almacén se comprueba `MAX_PROJECT_BYTES` al leer y al guardar.
- **Por qué**: un solo camino de validación para disco y navegador; `localStorage` ya lo usan los otros
  programas web.
- **Alternativas descartadas**: hacer `ProjectLibrary` genérico sobre `PresetFormat` (el formato de
  proyectos tiene otro límite y otro error); IndexedDB (asíncrono, otra spec).

## R2. Un solo render para escritorio y navegador

- **Decisión**: mover `song_frames`, `engine_with_samplers` y el bucle de render a
  `sinte_preset::studio::render` y añadir `write_wav` a cualquier `Write + Seek` (`hound`, que
  `sinte-preset` ya usa). Con `loaders`, el render usa el sample que ya tiene cargado la pista si su
  fuente coincide; si no, lo lee de disco como antes.
- **Por qué**: el WAV del navegador debe ser idéntico al de escritorio; en el navegador los samples del
  usuario solo existen en los cargadores (no hay ruta que releer).
- **Alternativas descartadas**: duplicar el render en `sinte-web` (dos caminos que se separan); hacer
  que `sinte-web` dependa de `sinte-app` (arrastra `cpal`/`midir`/CLI nativos).

## R3. Límite de la exportación en el navegador

- **Decisión**: 48 kHz, 2 s de cola y como máximo 300 s en total, comprobado antes de reservar memoria.
- **Por qué**: el WAV f32 estéreo se arma entero en memoria (`Cursor<Vec<u8>>`) y se copia una vez al
  `Blob`: 300 s ≈ 115 MB por copia, razonable en un navegador de escritorio; más arriesga quedarse sin
  memoria en `wasm32`.
- **Alternativas descartadas**: escribir en trozos con la API de streams (no está en todos los
  navegadores de escritorio y complica la descarga); WAV de 16 bits (cambiaría el formato respecto a
  escritorio).

## R4. Exportar sin hilos

- **Decisión**: `StudioApp::export` intenta el hilo `studio-export`; si `spawn` falla (como en
  `wasm32-unknown-unknown`), llama al exportador en línea.
- **Por qué**: un solo código para las dos plataformas, sin `cfg`; el escritorio no cambia.
- **Alternativas descartadas**: Web Worker (necesita otro módulo wasm y pasar el proyecto y los samples
  entre hilos: otra spec); trocear el render entre frames (más estado en la GUI por poca ganancia).

## R5. Descargar un archivo generado

- **Decisión**: `Blob` de tipo `audio/wav` → `URL.createObjectURL` → `<a download="<proyecto>.wav">` →
  `click()`; la URL se libera con `setTimeout` a los 60 s.
- **Por qué**: es la forma estándar y no necesita permisos; liberar enseguida corta la descarga en
  algunos navegadores.
- **Alternativas descartadas**: `showSaveFilePicker` (solo Chromium); `data:` URL (copia en base64,
  peor con archivos grandes).
