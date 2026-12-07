# Tasks: Sub-oscilador, PWM y chorus (012)

- [x] T001 Constantes y 4 `ParamId` (+ claves, specs, `OscillatorParams`, `ChorusMode`).
- [x] T002 Sub-oscilador en `oscillator.rs` / `voice.rs` (tests: mitad de frecuencia, nivel 0 = sonido anterior).
- [x] T003 PW y PWM en `waveform.rs` / `engine.rs` (tests: ciclo de trabajo, modulación, contrato de la forma).
- [x] T004 `chorus.rs` + `effects.rs` (tests: L ≠ R, bypass exacto, estabilidad, cambio de modo sin saltos).
- [x] T005 GUI: SUB/PW en OSCILLATOR, PWM en LFO, módulo CHORUS; tests de rejilla.
- [x] T006 Plugin (nombres/módulos), CLI `render`, preset de fábrica «Juno Strings».
- [x] T007 `make fmt lint test`, README, captura de la GUI.
- [x] T008 Forma SAW+PULSE (FR-1211): `waveform.rs`, motor, icono y selector, CLI, «Juno Strings».
