# Tasks: Cuerda pulsada (021)

- [x] T001 Constantes, `Waveform::Pluck` y `ParamId::PluckTone` (+ clave, spec, `OscillatorParams`).
- [x] T002 `string.rs` con TDD: afinación ±5 cents, agudos caen antes que la fundamental, TONE más brillante y
  largo, púa sin continua, redisparo sin vaciar, salida acotada.
- [x] T003 Voz y motor: púa en `start`, TONE suavizado, DETUNE separa L/R, otra forma de onda ignora TONE;
  tests de integración en `engine_render.rs` y propiedad en `properties.rs`.
- [x] T004 GUI: PLUCK en el selector con icono, perilla TONE, columnas reequilibradas; tests de rejilla.
- [x] T005 Plugin (nombre y módulo), CLI `render` (`--waveform pluck`, `--pluck-tone`), preset «Acoustic
  Guitar», descripción de `osc_save_preset` en MCP.
- [x] T006 `make fmt lint test`, README, captura de la GUI.
