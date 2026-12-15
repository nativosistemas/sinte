---
description: "Lista de tareas de la spec 016: Sinte Drums en el navegador"
---

# Tasks: Sinte Drums en el navegador (016)

**Input**: documentos de diseño en `specs/016-web-drums/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[contracts/web.md](contracts/web.md), [quickstart.md](quickstart.md)

**Tests**: obligatorios (Principio IV). Lo que corre solo en el navegador se valida con el build del CI y
la prueba del quickstart.

**Regla para cada tarea**: termina con `make fmt lint test` en verde y con las pruebas existentes sin
modificar.

## Format: `[ID] [P?] [Story] Description`

---

## Phase 1: Foundational

- [x] T001 Test primero: en `crates/sinte-web/src/lib.rs`, `each_program_keeps_its_own_keys` y
  `native_hint_names_the_binary_and_the_build_command`. Añadir `DRUMS_KIT_KEY_PREFIX` y `native_hint`.
- [x] T002 Separar lo común de `web/start.rs` (`boot`, `canvas`, `seed`, `audio_or_log`, `audio_label`,
  `run_panel`) y mover el montaje de Sinte Osc a `web/osc.rs`, sin cambiar su comportamiento.
- [x] T003 `web/app.rs`: trait `Panel` y `WebApp<P: Panel>`; `web/storage.rs`: `library::<F>(prefijo)`
  genérico.

## Phase 2: User Story 1 - Patrón en el navegador (P1) 🎯 MVP

- [x] T004 [US1] `DrumsApp::set_midi_port` en `crates/sinte-gui/src/drums/app.rs`.
- [x] T005 [US1] `web/drums.rs`: `DrumShared` con SEQ encendido, `DrumMachine` en
  `start_output_requested(StreamRequest::WEB)`, colas `rtrb` de GUI y MIDI, `DrumsApp` en `run_panel`.
- [x] T006 [US1] Binario `sinte-drums-web` (`src/bin/sinte-drums-web.rs`) en `crates/sinte-web/Cargo.toml`.
- [x] T007 [US1] Páginas: `web/style.css`, `web/osc.html` (antes `index.html`), `web/drums.html` y la
  portada `web/index.html`.
- [x] T008 [US1] `scripts/build-web.sh` construye todos los binarios web y el sitio con una carpeta por
  programa; comentario del `Makefile`.

## Phase 3: User Story 2 y 3 - MIDI y kits (P2)

- [x] T009 [US2] Web MIDI de la spec 015 conectado a la cola MIDI de Drums; la cabecera lo muestra vía
  `Panel::set_midi_port`.
- [x] T010 [US3] Kits propios con `storage::library(DRUMS_KIT_KEY_PREFIX)`.

## Phase 4: Polish

- [x] T011 CI: el job `web` publica `sinte-web`, `sinte-osc-web` y `sinte-drums-web`.
- [x] T012 [P] README («Sinte en el navegador»), `CLAUDE.md`, constitución 1.3.1 (PATCH: la plataforma web
  cubre Sinte Osc y Sinte Drums) y `contracts/web.md`.
- [ ] T013 Prueba manual del quickstart en un navegador real con WebGL y un controlador MIDI.
