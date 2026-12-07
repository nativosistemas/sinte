# Tasks: Sinte Studio (010)

**Input**: `specs/010-sinte-studio/` (spec, plan, research, data-model, contracts)
**Tests**: obligatorios (Principio IV): cada tarea de código empieza por su test en rojo.

Formato: `[ID] [P?] [Story] Descripción`. `[P]` = paralelizable (archivos distintos).

## Fase 1: Preparación

- [x] T001 Constantes `STUDIO_*`, `TICKS_PER_BEAT`, `BEATS_PER_BAR` en `crates/sinte-core/src/constants.rs`
- [x] T002 Esqueleto `crates/sinte-core/src/studio/mod.rs` y `pub mod studio` en `lib.rs`

## Fase 2: Fundamentos (bloquea todas las historias)

- [x] T003 [P] Tests + `studio/time.rs`: `bar_floor`, `bar_ceil`, `beat_round`, `Position::of`, `ticks_at` (cast auditado), `frames_per_tick`
- [x] T004 [P] Tests + `studio/params.rs`: `StudioParamId` (35) con `ParamTable`, `StudioParams`, `is_audible`
- [x] T005 [P] Tests + `studio/arrangement.rs`: `TrackIndex`, `ClipNote`, `Clip`, `Arrangement` y sus operaciones con límites
- [x] T006 Tests + `studio/song.rs`: `compile` (orden, corte en el fin del clip) y `song_channel` (ida y vuelta sin soltar en el audio)
- [x] T007 [P] Tests + `studio/recorder.rs`: `RecorderMessage`, `recorder_channel`
- [x] T008 Tests + `studio/shared.rs`: `StudioShared` con ranuras, selección, peticiones y publicación
- [x] T009 Tests + `studio/transport.rs`: ancla, `frame_of(tick)`, re-anclaje al cambiar el tempo, locate
- [x] T010 [P] Tests + `studio/metronome.rs`: clic por negra, acento en el tiempo 1, salida acotada

## Fase 3: US1 + US3 — tocar en vivo y mezclar (P1) 🎯 MVP del motor

- [x] T011 [US1] Tests + `studio/engine.rs`: ranuras con `Engine` y `DrumMachine`, tipo atómico, entrada en vivo a la pista seleccionada, suelta al cambiar de pista o de tipo
- [x] T012 [US3] Tests de mezcla: VOLUME/PAN suavizados, MUTE/SOLO, limitador del MASTER, picos por pista
- [x] T013 [US1] `StudioEngine` en `tests/instrument_contract.rs` (contrato común) y `tests/studio_properties.rs` (proptest: salida finita y acotada)

## Fase 4: US2 — grabar y reproducir (P1)

- [x] T014 [US2] Tests + reproducción de la `Song` exacta al frame, troceando bloques; intercambio de `Song` sin notas colgadas
- [x] T015 [US2] Tests + grabación en el motor: `Started`/`Note`/`Stopped` con la posición del bloque
- [x] T016 [US2] Tests + `studio/take.rs`: toma → clip (compases, notas abiertas, toma vacía, límite de notas)
- [x] T017 [US2] `tests/studio_timing.rs`: 10 min de canción a 3 tempos, 0 frames de error; independencia del troceo
- [x] T018 [P] [US4] Tests + `studio/history.rs`: `History<T>` acotado a 64

## Fase 5: US6 + US7 — proyectos y exportación (P1)

- [x] T019 [US6] Tests + `sinte-preset/src/studio/format.rs`: `Project` ↔ JSON v1 con validación completa y límites
- [x] T020 [US6] Tests + `Project::capture` / `Project::apply` sobre `StudioShared` + `Arrangement`
- [x] T021 [P] [US6] Tests + `sinte-preset/src/studio/library.rs`: `ProjectLibrary` (list, load, save, nombres válidos)
- [x] T022 [US7] Tests + `sinte-app/src/studio/render.rs`: exportación determinista, sin metrónomo, cola, límites
- [x] T023 [US7] `sinte-app/src/studio/cli.rs` + `src/bin/sinte-studio.rs` + `[[bin]]`; `tests/studio_cli_e2e.rs`

## Fase 6: GUI (US1–US5)

- [x] T024 Layout `sinte-gui/src/layout/studio.rs` con tests de rejilla
- [x] T025 [P] Widget `widgets/timeline.rs`: conversiones `tick ↔ x`, pintado de regla, carriles, clips y cursor
- [x] T026 [US1] `studio/panels/tracks.rs`: cabeceras de pista (selección, M, S, EDIT, borrar con confirmación)
- [x] T027 [US3] `studio/panels/mixer.rs`: VOLUME, PAN y medidor por pista + MASTER
- [x] T028 [US2] `studio/panels/transport.rs`: ⏮, PLAY, REC, METRO, TEMPO, posición, + SINTE/+ DRUMS, UNDO/REDO/DUP/DEL
- [x] T029 [US6] `studio/project_bar.rs`: ◀ ▶, OPEN, NEW, SAVE (nombre), EXPORT, `*`
- [x] T030 [US1] `studio/keys.rs` + `studio/app.rs`: `StudioApp`, teclado por tipo de pista, toma en curso, envío de la `Song`, recogida de las viejas
- [x] T031 [US5] Vista EDIT con `SinteApp` / `DrumsApp` incrustados por ranura
- [x] T032 Test de controles (dentro de su módulo, ≥ 24 × 24, sin solapes)
- [x] T033 `sinte-app/src/studio/run.rs`: modo en vivo (audio, MIDI, monitor, exportador en hilo)

## Fase 7: Pulido

- [x] T034 [P] Makefile (`studio-run`, `studio-render`, `studio-smoke`) y README
- [x] T035 `make fmt lint test` en verde; smoke de GUI con captura
- [ ] T036 Validación manual: tocar, grabar y exportar con audio real (persona)
