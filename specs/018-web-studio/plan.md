# Implementation Plan: Sinte Studio en el navegador (018)

**Branch**: `claude/sinte-web-studio` | **Date**: 2026-12-15 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/018-web-studio/spec.md`

## Summary

Sinte Studio se monta en `sinte-web` como un programa más: módulo `web/studio.rs`, binario
`sinte-studio-web`, página `web/studio.html`. Para eso el estudio deja de suponer un directorio y un hilo:

- **`sinte-preset`**: `ProjectLibrary::in_store(store, prefijo)` (como `PresetLibraryOf`); `save`
  devuelve `Option<PathBuf>` (sin ruta en un almacén). Nuevo módulo `studio::render` con lo que estaba en
  `sinte-app`: `song_frames`, `engine_with_samplers` y el bucle de render (`render_project`), más
  `write_wav` (a cualquier `Write + Seek`) y `export_frames` (límites de la exportación).
- **`sinte-app`**: el render y el modo en vivo usan ese módulo; el exportador recibe la biblioteca de
  proyectos y calcula ahí la ruta del WAV.
- **`sinte-gui`**: `StudioContext.libraries: StudioLibraries` (en vez de `presets_dir`),
  `Exporter = Fn(Project) -> Result<String, String>`, `browser_files: Option<BrowserFilesFactory>` para
  los editores SAMPLER y `StudioApp::set_midi_port`. EXPORT corre en un hilo si se puede y, si no, en
  el de la GUI.
- **`sinte-web`**: `web/files.rs` (el `WebFiles` de la spec 017, ahora compartido), `web/studio.rs` con
  el motor, ocho cargadores sin hilo, bibliotecas en `localStorage` y el exportador que descarga el WAV.

## Technical Context

**Language/Version**: Rust 1.99.1, edición 2024; destino extra `wasm32-unknown-unknown`

**Primary Dependencies**: ninguna nueva; `web-sys` gana las features `BlobPropertyBag`,
`HtmlAnchorElement` y `Url`

**Storage**: proyectos en `localStorage` (`sinte-studio/projects/<nombre>`); presets y kits en las claves
de los otros programas; samples del usuario solo en memoria

**Testing**: `cargo test` en nativo (biblioteca en almacén, render compartido: longitud, determinismo,
WAV en memoria, samples de los cargadores, límites; nombre del archivo), clippy `wasm32` y build del
sitio en CI, prueba manual del quickstart

**Constraints**: Principio I; sin `unsafe`; escritorio y plugin sin cambios de comportamiento

## Decisiones de bajo nivel fijadas (no negociables para los agentes)

| Tema | Decisión | Dónde |
|------|----------|-------|
| Proyectos | `ProjectLibrary` con `Location::{Dir, Store}`; en almacén, `load`/`save` comprueban `MAX_PROJECT_BYTES` y `wav_path_for` da `NotFound` (R1) | `sinte-preset::studio::library` |
| Render compartido | `render_project(project, rate, total, loaders, block, sink)`; `write_wav` f32 estéreo; con `loaders`, una pista usa el sample ya cargado si su fuente coincide (R2) | `sinte-preset::studio::render` |
| Límites | `export_frames` ⇒ `ExportLimit::{Empty, TooLong}`; web: `WEB_EXPORT_SAMPLE_RATE_HZ` 48 000, `WEB_EXPORT_TAIL_SECONDS` 2, `WEB_EXPORT_MAX_SECONDS` 300 (R3) | `sinte-core::constants` |
| Exportador | `Exporter = Arc<dyn Fn(Project) -> Result<String, String> + Send + Sync>`; hilo `studio-export` y, si `spawn` falla, en línea (R4) | `sinte-gui::studio::app` |
| Bibliotecas | `StudioLibraries { synth, drums, sampler, projects }`, `in_dir` en escritorio | `sinte-gui::studio::app` |
| Editores SAMPLER | `BrowserFilesFactory = Arc<dyn Fn(&Arc<SampleLoader>) -> Box<dyn BrowserFiles>>`; `None` en escritorio | `sinte-gui::studio::app` |
| Descarga | `Blob` (`audio/wav`) → `URL.createObjectURL` → `<a download>` → `click`; la URL se libera a los 60 s (R5) | `sinte-web::web::studio` |
| Nombre del WAV | `export_file_name`: sin `/ \ : * ? " < > |` ni control; vacío ⇒ `sinte-studio.wav` | `sinte-web::lib` |
| Sin hilos | ocho `SampleLoader::detached()`; `StudioPanel` llama a `service()` en todos cada frame | `sinte-web::web::studio` |
| CI | artefacto nuevo `sinte-studio-web` | `.github/workflows/ci.yml` |

## Constitution Check

| Principio | Cumplimiento | Estado |
|-----------|--------------|--------|
| I. Tiempo real | Mismo motor y callback; el render de EXPORT es offline; los samples retirados se liberan en `service()`. | ✅ |
| II. Numérico | Sin cambios en el DSP; las cuentas de frames van en `u64` con `saturating_*`. | ✅ |
| III. Seguro | Proyectos validados igual que en disco, con límite de tamaño también al leer del almacén; nombre del WAV saneado; máximo de duración antes de reservar memoria. | ✅ |
| IV. Test-first | Tests de `in_store`, `export_frames`, `render_project`, `write_wav`, samples de los cargadores y `export_file_name`; los del render de escritorio siguen sin cambios. | ✅ |
| V. Capas | El render vive en `sinte-preset` (sin E/S propia: escribe en un `Write`); `sinte-gui` solo conoce traits y closures; el navegador solo en `sinte-web`. | ✅ |
| VI. Observabilidad | Mismos eventos `studio_export_*`; `studio_project_saved` con `path=navegador` en la web ([contracts/web.md](contracts/web.md)). | ✅ |
| VII. Clean code | Constantes con unidad en `constants.rs`; sin duplicar el render. | ✅ |
| VIII. YAGNI | Sin Web Worker ni IndexedDB. | ✅ |
| IX. Interfaz | Mismo panel; no hay controles nuevos. | ✅ |
| Restricciones técnicas | Enmienda PATCH (v1.3.3): la plataforma web cubre también Sinte Studio. | ✅ (enmienda) |

## Project Structure

```text
crates/sinte-core/src/constants.rs              # + WEB_EXPORT_SAMPLE_RATE_HZ, _TAIL_SECONDS, _MAX_SECONDS
crates/sinte-preset/src/studio/{library.rs, render.rs (NUEVO), mod.rs}
crates/sinte-app/src/studio/{render.rs, run.rs}
crates/sinte-gui/src/studio/{app.rs, mod.rs}
crates/sinte-web/ Cargo.toml (+ bin, features)  src/lib.rs  src/bin/sinte-studio-web.rs (NUEVO)
                  src/web/{mod.rs, files.rs (NUEVO, de sampler.rs), sampler.rs, storage.rs, studio.rs (NUEVO)}
web/ index.html  studio.html (NUEVO)   scripts/build-web.sh   Makefile   .github/workflows/ci.yml
README.md  CLAUDE.md  .specify/memory/constitution.md (1.3.2 → 1.3.3)
```

## Riesgos

1. **Prueba en navegador real**: el CI no abre la página; grabar, guardar, exportar y descargar solo se
   prueban a mano (quickstart).
2. **Panel congelado al exportar**: sin hilos, una canción de varios minutos tarda unos segundos en
   renderizarse; el panel no responde mientras tanto y, como el audio también se agenda desde la
   página, puede cortarse.
3. **Memoria**: 5 minutos de WAV f32 estéreo son ~115 MB, y unos instantes hay dos copias (Rust y el
   `Blob`); por eso el máximo.
