# Implementation Plan: Sinte Sampler en el navegador (017)

**Branch**: `claude/sinte-web-sampler` | **Date**: 2026-12-15 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/017-web-sampler/spec.md`

## Summary

Sinte Sampler se monta en `sinte-web` como un programa más (spec 016): módulo `web/sampler.rs`, binario
`sinte-sampler-web`, página `web/sampler.html`. Lo nuevo es que el usuario aporta archivos:

- **`sinte-preset`**: `SampleRef::Browser(nombre)` y `SampleLoader::load_bytes(nombre, bytes, origen)`,
  que valida los bytes con el mismo `read_wav` que un archivo de disco, guarda el sample en la sesión
  (memoria) y lo hace sonar. Cargar `Browser(nombre)` lo busca en la sesión; si no está, `NotFound`
  (sample que falta, FR-1463). El formato de preset lo guarda como `{"browser": nombre}`.
- **`sinte-gui`**: `SamplerContext.browser_files: Option<Box<dyn BrowserFiles>>`. Si hay, LOAD llama a
  `pick()` y lo soltado a `dropped(file)`; si no, el camino de rutas de siempre.
- **`sinte-web`**: `WebFiles` implementa `BrowserFiles` con un `<input type="file">` oculto y la lectura
  asíncrona (`File.arrayBuffer`, `DroppedFile::bytes_async`), y llama a `load_bytes`.

## Technical Context

**Language/Version**: Rust 1.99.1, edición 2024; destino extra `wasm32-unknown-unknown`

**Primary Dependencies**: ninguna nueva de terceros; `web-time` (ya en el workspace) pasa a
`sinte-preset` (research R2); `web-sys` gana las features `Blob`, `File`, `FileList`, `HtmlInputElement`

**Storage**: presets en `localStorage` (`sinte-sampler/presets/<nombre>`); samples del usuario solo en
memoria

**Testing**: `cargo test` en nativo (carga desde bytes, nombres, formato, límite de tamaño, gancho del
panel), clippy `wasm32` y build del sitio en CI, prueba manual del quickstart

**Constraints**: Principio I; sin `unsafe`; escritorio y plugin sin cambios de comportamiento

## Decisiones de bajo nivel fijadas (no negociables para los agentes)

| Tema | Decisión | Dónde |
|------|----------|-------|
| Referencia del sample | `SampleRef::Browser(String)`, nombre ya saneado con `browser_sample_name` (R1) | `sinte-preset::sampler::loader` |
| Sesión | `VecDeque` con como máximo `BROWSER_SAMPLE_SLOTS` (4) samples; el mismo nombre reemplaza; se descarta el más antiguo (R1) | `sinte-preset::sampler::loader` |
| Carga | `load_bytes` → `read_wav(Cursor)` → sesión → carga normal; error ⇒ `Failed`, sigue el anterior. `fail_browser` para lo que no se llega a leer; `mark_loading` mientras se lee (R3) | `sinte-preset::sampler::loader` |
| Tiempo | `web_time::Instant` en el cargador (`std::time::Instant` entra en pánico en `wasm32`) (R2) | `sinte-preset` |
| Formato | `{"browser": nombre}`; nombre no válido ⇒ `InvalidSample` (R1) | `sinte-preset::sampler::format` |
| Gancho del panel | trait `BrowserFiles { pick, dropped }` en `sinte-gui::sampler::load`; `last_dropped` sin exigir ruta (R4) | `sinte-gui` |
| Lectura en el navegador | `<input type="file" id="sample-file" hidden>` en `body`, `accept` WAV; tamaño comprobado con `browser_file_fits` antes de leer (R3) | `sinte-web::{lib, web::sampler}` |
| Sin hilo | `SampleLoader::detached()` carga en el hilo que llama; `SamplerPanel` llama a `service()` cada frame (R5) | `sinte-web::web::sampler` |
| Presets | `SAMPLER_PRESET_KEY_PREFIX = "sinte-sampler/presets/"` | `sinte-web::lib` |
| CI | artefacto nuevo `sinte-sampler-web` | `.github/workflows/ci.yml` |

## Constitution Check

| Principio | Cumplimiento | Estado |
|-----------|--------------|--------|
| I. Tiempo real | El callback es el mismo; el swap de sample va por la cola del motor; liberar samples retirados ocurre en `service()`, fuera del callback. | ✅ |
| II. Numérico | Sin cambios en el DSP. `browser_file_fits` compara en `f64` sin `as`. | ✅ |
| III. Seguro | Bytes validados por el mismo `read_wav` (límites de tamaño, duración, formato); nombre saneado; tamaño comprobado antes de leer. Los datos no salen del equipo. | ✅ |
| IV. Test-first | Tests de `load_bytes`, sesión, nombres, formato, `fail_browser`, `browser_file_fits`, `last_dropped`. | ✅ |
| V. Capas | `sinte-preset` sigue sin conocer el navegador (solo bytes y nombres); `sinte-gui` solo conoce un trait. | ✅ |
| VI. Observabilidad | Mismos eventos `sample_*`; nuevo `file_picker_unavailable` ([contracts/web.md](contracts/web.md)). | ✅ |
| VII. Clean code | Constantes con nombre en `constants.rs`. | ✅ |
| VIII. YAGNI | Sin IndexedDB ni micrófono. | ✅ |
| IX. Interfaz | Mismo panel; no hay controles nuevos. | ✅ |
| Restricciones técnicas | Enmienda PATCH (v1.3.2): la plataforma web cubre también Sinte Sampler. | ✅ (enmienda) |

## Project Structure

```text
crates/sinte-core/src/constants.rs          # + BROWSER_SAMPLE_SLOTS, MAX_BROWSER_SAMPLE_NAME_BYTES
crates/sinte-preset/ Cargo.toml (+ web-time)  src/sampler/{loader.rs, format.rs}
crates/sinte-gui/src/sampler/{load.rs (BrowserFiles, last_dropped), app.rs, mod.rs}
crates/sinte-app/src/sampler/{render.rs, run.rs}   crates/sinte-plugin/src/sampler/extensions.rs
crates/sinte-gui/src/studio/app.rs          # browser_files: None
crates/sinte-web/ Cargo.toml (+ bin, features)  src/lib.rs  src/bin/sinte-sampler-web.rs
                  src/web/{mod.rs, sampler.rs (NUEVO)}
web/ index.html  sampler.html (NUEVO)   scripts/build-web.sh   Makefile   .github/workflows/ci.yml
README.md  CLAUDE.md  .specify/memory/constitution.md (1.3.1 → 1.3.2)
```

## Riesgos

1. **Prueba en navegador real**: el CI no abre la página; el selector de archivos y el arrastre solo se
   prueban a mano (quickstart).
2. **Memoria**: hasta 4 samples de hasta 60 s en memoria del navegador; con samples largos en estéreo
   eso son decenas de MB, aceptable en escritorio.
3. **Carga en el hilo principal**: sin hilos, decodificar un WAV grande congela el panel un momento.
