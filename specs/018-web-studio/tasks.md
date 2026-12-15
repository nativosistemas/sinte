---
description: "Lista de tareas de la spec 018: Sinte Studio en el navegador"
---

# Tasks: Sinte Studio en el navegador (018)

**Input**: documentos de diseño en `specs/018-web-studio/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[contracts/web.md](contracts/web.md), [quickstart.md](quickstart.md)

**Tests**: obligatorios (Principio IV). Lo que corre solo en el navegador se valida con el build del CI y
la prueba del quickstart.

**Regla para cada tarea**: termina con `make fmt lint test` en verde y con las pruebas existentes sin
modificar.

## Phase 1: Foundational

- [x] T001 Test primero: `projects_live_in_a_text_store_too` en `studio/library.rs`; `ProjectLibrary`
  con `Location::{Dir, Store}`, `in_store`, `dir() -> Option`, `save -> Option<PathBuf>`.
- [x] T002 Test primero: `export_length_has_limits`, `render_is_exact_in_length_deterministic_and_audible`,
  `wav_bytes_hold_every_frame` y `studio_loaders_lend_their_samples_to_the_export` en el nuevo
  `sinte-preset/src/studio/render.rs`.
- [x] T003 Mover `song_frames`, `engine_with_samplers` y el bucle de render de `sinte-app` a
  `sinte_preset::studio::render`; `render_project`, `write_wav`, `export_frames`. `sinte-app` los usa
  (sus tests no cambian).
- [x] T004 Constantes `WEB_EXPORT_SAMPLE_RATE_HZ`, `WEB_EXPORT_TAIL_SECONDS` y `WEB_EXPORT_MAX_SECONDS`.

## Phase 2: User Story 1 y 2 - Estudio y proyectos (P1) 🎯 MVP

- [x] T005 [US1] `StudioLibraries`, `BrowserFilesFactory`, `browser_files` y `set_midi_port` en
  `sinte-gui::studio`; escritorio con `StudioLibraries::in_dir`.
- [x] T006 [US1] `web/files.rs` (el `WebFiles` de la spec 017, compartido) y `storage::store`.
- [x] T007 [US1] `web/studio.rs`: motor con ocho cargadores sin hilo, `StudioPanel` con `service()`,
  editores SAMPLER con `WebFiles`.
- [x] T008 [US2] Proyectos en `localStorage` con `STUDIO_PROJECT_KEY_PREFIX`; presets y kits con las
  claves de los otros programas.
- [x] T009 [US1] Binario `sinte-studio-web`, `web/studio.html`, portada y `scripts/build-web.sh`.

## Phase 3: User Story 3 y 4 - Exportar y MIDI (P2)

- [x] T010 [US3] Test primero: `exported_files_are_named_after_the_project`; `export_file_name`.
- [x] T011 [US3] Exportador en un hilo o, si no se puede, en línea; exportador web con `write_wav` en
  memoria y descarga por `Blob`.
- [x] T012 [US4] Web MIDI conectado a la cola MIDI del estudio.

## Phase 4: Polish

- [x] T013 CI: artefacto `sinte-studio-web`.
- [x] T014 [P] README, `CLAUDE.md`, `Makefile`, constitución 1.3.3 y `contracts/web.md`.
- [ ] T015 Prueba manual del quickstart en un navegador real (grabar, guardar, exportar, MIDI, audio).
