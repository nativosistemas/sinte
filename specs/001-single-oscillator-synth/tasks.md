---
description: "Task list for 001-single-oscillator-synth"
---

# Tasks: Sintetizador de un oscilador (Sinte Osc)

**Input**: `specs/001-single-oscillator-synth/` (plan.md, spec.md, data-model.md, contracts/, research.md)

**Tests**: OBLIGATORIOS (Constitución, Principio IV). Cada test se escribe antes que su implementación y
se observa fallar. Cada tarea de implementación termina con un paso de refactorización en verde.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: puede ejecutarse en paralelo (archivos distintos, sin dependencias)
- **[Story]**: US1..US4 según spec.md

## Phase 1: Setup

- [x] T001 Crear workspace `Cargo.toml` con `[workspace.lints]` (forbid unsafe, clippy pedantic, unwrap_used deny, missing_docs) y los 4 crates en `crates/`
- [x] T002 [P] `rust-toolchain.toml` (1.99.1 + rustfmt + clippy), `rustfmt.toml`, `clippy.toml`
- [x] T003 [P] `deny.toml` (advisories, licencias permitidas, orígenes solo crates.io, bans)
- [x] T004 [P] `Makefile` con objetivos `fmt lint test cov deny audit bench ci run render`
- [x] T005 [P] `.gitignore`, `SECURITY.md`, `README.md`, `CLAUDE.md`

## Phase 2: Foundational (bloquea todas las historias)

- [x] T006 [P] `sinte-core/src/constants.rs`: todas las constantes con unidad en el nombre
- [x] T007 [P] Tests + `sinte-core/src/frame.rs` (`StereoFrame`, `SampleRate` con lista blanca)
- [x] T008 [P] Tests + `sinte-core/src/phase.rs` (Q0.32, `increment_for`, `to_unit`, `from_cycles`)
- [x] T009 [P] Tests + `sinte-core/src/pitch.rs` (nota+semitonos+cents → Hz, saturación a Nyquist)
- [x] T010 [P] Tests + `sinte-core/src/noise.rs` (xorshift64*, determinismo, rango)
- [x] T011 [P] Tests + `sinte-core/src/smoother.rs` (one-pole τ, convergencia, snap)
- [x] T012 [P] Tests + `sinte-core/src/metrics.rs` (`EngineMetrics`, `StreamState`, carga en ‰)
- [x] T013 Tests + `sinte-core/src/params.rs` (`ParamId`, `ParamSpec`, `OscillatorParams`, `sanitize`)
- [x] T014 Tests + `sinte-core/src/param_store.rs` (atómicos, NaN rechazado, clamp, `ParamSource`)
- [x] T015 Tests + `sinte-core/src/events.rs` (`Note`, `NoteEvent`, cola SPSC, `NoteSink`, drops contados)

**Checkpoint**: tipos de frontera listos; `cargo test -p sinte-core` en verde.

## Phase 3: User Story 1 — Tocar notas (P1) 🎯 MVP

### Tests (primero, deben fallar)

- [x] T016 [P] [US1] Unit tests de formas de onda en `sinte-core/src/waveform.rs` (rango, simetría, PolyBLEP)
- [x] T017 [P] [US1] Unit tests de `note_stack.rs` (prioridad última nota, capacidad 16, duplicados)
- [x] T018 [P] [US1] Unit tests de `envelope.rs` (ataque 5 ms, release 30 ms, legato, retrigger desde nivel)
- [x] T019 [US1] Integración `sinte-core/tests/engine_render.rs`: A4 = 440 Hz ± 0,5 % por cruces por cero; release a silencio; legato vuelve a la nota anterior
- [x] T020 [US1] Propiedades `sinte-core/tests/properties.rs`: salida finita y |x| ≤ 1 para todo parámetro/nota

### Implementación

- [x] T021 [P] [US1] `polyblep.rs` + `waveform.rs` (trait `Shape`, 6 formas, único `match` en `Waveform::shape`)
- [x] T022 [P] [US1] `note_stack.rs` y `envelope.rs`
- [x] T023 [US1] `oscillator.rs` (dos acumuladores L/R, reset con PHASE RAND)
- [x] T024 [US1] `engine.rs` (`Engine::new/set_params/handle_event/next_frame/render`)
- [x] T025 [US1] `sinte-audio/src/channel_map.rs` + tests (1, 2, >2 canales; i16/u16/f32)
- [x] T026 [US1] `sinte-audio/src/processor.rs` + `tests/processor_contract.rs` (drena colas, bloques de 64, sin alloc)
- [x] T027 [US1] `sinte-audio/src/cpal_backend.rs` (selección de formato, callbacks, error → métricas)
- [x] T028 [US1] `sinte-audio/src/midi.rs` (`parse_midi` puro + tests; conexión midir)
- [x] T029 [US1] `sinte-gui/src/keyboard.rs` + tests (mapa QWERTY, octavas, sin repetición)
- [x] T030 [US1] `sinte-gui` tema + `wave_selector.rs` + `badge.rs` + `app.rs` (envía notas, selecciona onda)
- [x] T031 [US1] `sinte-app/src/run.rs` + `main.rs`: composición GUI + audio + MIDI con degradación elegante

**Checkpoint**: la app suena con teclado/MIDI; US1 verificable de forma independiente.

## Phase 4: User Story 2 — Modelar el timbre (P2)

- [x] T032 [P] [US2] Tests de motor: COARSE +12 → 880 Hz, FINE +100 → 466,16 Hz, VOLUME 0 → silencio, pan extremo, invert
- [x] T033 [P] [US2] `sinte-gui/src/format.rs` + tests (st, ct, %, dB, L/C/R)
- [x] T034 [US2] Widgets `knob.rs` y `vslider.rs` (arrastre, Shift fino, rueda, doble clic = defecto, tooltip)
- [x] T035 [US2] Panel completo en `app.rs`: PHASE OFS, DETUNE, COARSE, FINE, STEREO PHASE, PAN, VOLUME, PHASE RAND, INVERT

## Phase 5: User Story 3 — Render offline (P3)

- [x] T036 [US3] E2E `sinte-app/tests/cli_e2e.rs`: render válido (WAV leído con hound, frecuencia), rango inválido → 2, determinismo, no sobrescribe
- [x] T037 [US3] `sinte-app/src/cli.rs` (clap derive con rangos) y `render.rs` (`RenderRequest` validado, bloques de 512)

## Phase 6: User Story 4 — Monitoreo (P3)

- [x] T038 [P] [US4] `sinte-app/src/logging.rs` (pretty/json, `RUST_LOG`, panic hook `app_panic`)
- [x] T039 [US4] `sinte-audio/src/monitor.rs` + tests (resumen de métricas, umbral 80 %, parada por Drop)
- [x] T040 [US4] Barra inferior de la GUI: carga DSP, xruns, estado ("Sin audio")
- [x] T041 [US4] E2E: `--log-format json render` emite `render_started`/`render_finished` en JSON

## Phase 7: Polish & DevSecOps

- [x] T042 [P] `.github/workflows/ci.yml` (fmt, clippy, test matriz, cobertura ≥ 85 % core, deny, audit, gitleaks)
- [x] T043 [P] `.github/workflows/release.yml` (binarios, SBOM CycloneDX, SHA256SUMS, attestation) y `dependabot.yml`
- [x] T044 [P] `sinte-core/benches/engine.rs` (criterion, `engine_render_512`)
- [x] T045 Refactor final: revisar duplicación, nombres y tamaño de funciones; `make ci` en verde
- [x] T046 Ejecutar validaciones de `quickstart.md`

## Dependencies & Execution Order

- Setup → Foundational → US1 → (US2 ∥ US3 ∥ US4) → Polish.
- Dentro de cada historia: tests → modelos/DSP → integración → GUI/app.
- US3 depende solo de `sinte-core` (no de audio ni GUI): puede desarrollarse en paralelo a US1-GUI.
