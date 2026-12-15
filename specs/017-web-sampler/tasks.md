---
description: "Lista de tareas de la spec 017: Sinte Sampler en el navegador"
---

# Tasks: Sinte Sampler en el navegador (017)

**Input**: documentos de diseño en `specs/017-web-sampler/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[contracts/web.md](contracts/web.md), [quickstart.md](quickstart.md)

**Tests**: obligatorios (Principio IV). Lo que corre solo en el navegador se valida con el build del CI y
la prueba del quickstart.

**Regla para cada tarea**: termina con `make fmt lint test` en verde y con las pruebas existentes sin
modificar.

## Phase 1: Foundational

- [x] T001 Constantes `BROWSER_SAMPLE_SLOTS` y `MAX_BROWSER_SAMPLE_NAME_BYTES` en
  `crates/sinte-core/src/constants.rs`.
- [x] T002 Test primero: `browser_names_keep_only_the_file_name`, `browser_bytes_load_and_stay_in_the_session`,
  `browser_samples_outside_the_session_are_missing`, `broken_browser_bytes_keep_the_previous_sample`,
  `browser_files_that_cannot_be_read_fail_without_losing_the_sample` y
  `the_session_keeps_only_the_newest_browser_samples` en `sampler/loader.rs`.
- [x] T003 `SampleRef::Browser`, `browser_sample_name`, sesión en memoria, `load_bytes`, `fail_browser`,
  `mark_loading`; `web_time::Instant` en el cargador.
- [x] T004 Test primero y formato `{"browser": nombre}` en `sampler/format.rs`.

## Phase 2: User Story 1 - Tocar un sample (P1) 🎯 MVP

- [x] T005 [US1] `BrowserFiles`, `last_dropped` (con test) y `set_midi_port` en el panel del sampler;
  `browser_files: None` en escritorio, plugin y Studio.
- [x] T006 [US1] `browser_file_fits` y `SAMPLER_PRESET_KEY_PREFIX` con tests en `sinte-web/src/lib.rs`.
- [x] T007 [US1] `web/sampler.rs`: cargador sin hilo con «Init», `Sampler` en `StreamRequest::WEB`,
  `SamplerPanel` con `service()`, `WebFiles` (selector y arrastre).
- [x] T008 [US1] Binario `sinte-sampler-web`, `web/sampler.html`, portada y `scripts/build-web.sh`.

## Phase 3: User Story 2 y 3 - Presets y MIDI (P2)

- [x] T009 [US2] Presets propios con `storage::library(SAMPLER_PRESET_KEY_PREFIX)`.
- [x] T010 [US3] Web MIDI conectado a la cola MIDI del sampler.

## Phase 4: Polish

- [x] T011 CI: artefacto `sinte-sampler-web`.
- [x] T012 [P] README, `CLAUDE.md`, `Makefile`, constitución 1.3.2 y `contracts/web.md`.
- [ ] T013 Prueba manual del quickstart en un navegador real (selector, arrastre, MIDI, audio).
