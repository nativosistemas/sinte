# Tasks: Plugin CLAP / VST3 (008)

- [x] T001 Enmienda 1.2.0 de la constitución (Principios III y V, restricciones técnicas).
- [x] T002 `sinte-core`: `midi.rs` (parser movido desde `sinte-audio`) y máscara de edición en `ParamStore` (tests).
- [x] T003 `sinte-gui`: `eframe` opcional, `SinteApp::show`, `release_all_notes`, gestos en `drive_param`.
- [x] T004 `sinte-plugin`: `params.rs` (ids, nombres, rango, texto ↔ valor; tests de ida y vuelta).
- [x] T005 `sync.rs` (`HostSync`; tests de gestos), `synth.rs` (bloques a canales separados; tests), `state.rs` (tests).
- [x] T006 `plugin.rs` + `extensions.rs`: ciclo de vida, proceso exacto a la muestra, puertos, parámetros, estado.
- [x] T007 `editor.rs`: panel incrustado, tamaño y escala (tests de `fit_size`).
- [x] T008 `tests/host_contract.rs` con `clack-host` (SC-801).
- [x] T009 VST3 con `clap-wrapper`; `scripts/bundle-plugin.sh`; `make plugin` / `plugin-install`; CI y release.
- [x] T010 Smoke del binario (símbolos, fábricas) y del editor en X11; `make fmt lint test`; README.
- [ ] T011 Prueba manual en un DAW (Bitwig / Reaper / Ardour) y en Windows y macOS.
