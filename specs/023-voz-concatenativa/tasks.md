# Tasks: Sinte Voz con bancos de voz grabados (023)

**Input**: `plan.md`, `research.md`, `data-model.md`, `contracts/`, `quickstart.md`.
TDD: cada tarea de código empieza por su test.

## Phase 1: Setup

- [ ] T001 Constantes de bancos en `crates/sinte-core/src/constants.rs` (data-model, «Constantes nuevas»)
- [ ] T002 `encoding_rs` en `crates/sinte-preset/Cargo.toml` y justificación en `research.md` (R2); `cargo deny` en verde

## Phase 2: Foundational (núcleo sin audio)

- [ ] T003 [P] `singer/bank/units.rs`: grupos de ataque y coda del español, `Prev`, `UnitKey`, índices
- [ ] T004 [P] `singer/bank/maps.rs` + `kana.rs`: símbolos por fonema y esquema, candidatos y sustitutos ([alias-maps](contracts/alias-maps.md)); test con la tabla de palabras de la 022
- [ ] T005 `singer/bank/mod.rs`: `VoiceBank`, `Fragment`, `Mark`, `BankParts`, validación de invariantes, `UnitTable` y `detect_scheme`
- [ ] T006 [P] `singer/bank/pitch.rs`: YIN (decimado) y marcas de período; tests con senoidales y glotales de la 022
- [ ] T007 Articulador: `UnitCue` por ataque, coda y final; `VoiceFrame` con `units`, `now`, `release_at`, `engine`; tests de anclas

## Phase 3: US1 — Cantar una partitura con un banco (P1) 🎯 MVP

- [ ] T008 [US1] `singer/bank/psola.rs`: `FragmentPlayer` (TD-PSOLA, zona fija, estiramiento, sostén, lectura de Hermite); afinación ±10 cents y duración
- [ ] T009 [US1] `singer/bank/backend.rs` + `link.rs`: `BankBackend` (3 reproductores, fundidos en overlap, VC + CV) y cola de bancos con retiro
- [ ] T010 [US1] `singer/bank/dual.rs` + parámetro ENGINE (24.º) + `Singer` con `DualBackend`; sin banco, salida idéntica a la 022 (test bit a bit)
- [x] T011 [P] [US1] `sinte-preset/src/singer/bank/`: texto (BOM, UTF-8, Shift-JIS, UTF-16), `oto.ini`, `.frq`, `prefix.map`, WAV, rutas confinadas, límites; `load_bank` + `BankReport`; proptest con bancos aleatorios
- [x] T012 [US1] Banco sintético para tests (`synthetic.rs`, generado con formantes, ES VCCV mínimo)
- [x] T013 [US1] Tests de integración `tests/singer_bank.rs`: afinación, determinismo, bloques, avisos, compatibilidad 022
- [x] T014 [US1] Partitura v2 (`bank`, `engine`, `scheme`) y proyecto (`bank` por pista VOZ); estudio: banco por ranura (`take_bank_sender`, `set_bank_immediate`) y render
- [x] T015 [US1] CLI: `render --bank/--engine/--scheme`, `banco info`; e2e con el banco sintético
- [ ] T016 [US1] `make voz-escucha BANCO=…` y ronda de escucha con Camila (resultado del autor)

## Phase 4: US2 — Motor y banco en el programa (P1)

- [ ] T017 [US2] Preset v2 (`engine`, `bank`); v1 se lee y se escribe igual
- [ ] T018 [US2] Cargador de bancos fuera del audio (hilo propio, `bank_loaded`/`bank_rejected`), compartido por panel y estudio
- [ ] T019 [US2] Panel Sinte Voz: selector de carpeta, ENGINE, informe y atribución; controles de formantes inactivos con banco; `hit_rects()`
- [ ] T020 [US2] Estudio: banco por pista VOZ en su editor; proyecto lo guarda; `play --bank`

## Phase 5: US3 — Banco propio (P2)

- [ ] T021 [US3] `assets/voz/lista-es-vccv.txt` y `sinte-voz banco lista`
- [ ] T022 [US3] `sinte-voz banco oto`: oto.ini y .frq automáticos; test con grabaciones sintéticas (≥ 90 % de alias ubicados)

## Phase 6: US4 y US5 — Web y MCP (P3)

- [ ] T023 [US4] Web: `.zip` del banco (crate `zip`, solo wasm32), límites antes de descomprimir
- [ ] T024 [US5] MCP: `voz/bancos/<nombre>/` solo lectura, `bank`/`engine` en `voz_*`, `voz_bank_info`; contrato 020 y `TOOLS`

## Phase 7: Polish

- [ ] T025 Benchmark `singer_bank` (< 15 % de un núcleo) y tiempo de carga (< 5 s / 150 MB)
- [ ] T026 README, `CLAUDE.md` (decisiones de bancos), LEEME, logging-events
- [ ] T027 `make fmt lint test`, CI en verde, quickstart de punta a punta
