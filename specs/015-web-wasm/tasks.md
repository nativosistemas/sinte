---
description: "Lista de tareas de la spec 015: Sinte Osc en el navegador"
---

# Tasks: Sinte Osc en el navegador (015)

**Input**: documentos de diseño en `specs/015-web-wasm/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[contracts/web.md](contracts/web.md), [quickstart.md](quickstart.md)

**Tests**: obligatorios (Principio IV). Lo que corre solo en el navegador se valida con el build del CI y
la prueba del quickstart.

**Regla para cada tarea**: termina con `make fmt lint test` en verde y con las pruebas existentes sin
modificar, salvo el ajuste de `PresetLibrary::dir()` (T004).

## Format: `[ID] [P?] [Story] Description`

---

## Phase 1: Setup

- [x] T001 Spike (research R0): compilar cada crate para `wasm32-unknown-unknown` y anotar qué falla.
- [x] T002 [P] Añadir a `crates/sinte-core/src/constants.rs` `WEB_AUDIO_CHANNELS = 2`,
  `WEB_AUDIO_SAMPLE_RATE_HZ = 48_000` y `WEB_AUDIO_BUFFER_FRAMES = 1_024`, con `///`.
- [x] T003 [P] Crear `crates/sinte-web` (binario `sinte-osc-web`, `lib.rs` puro con
  `#![forbid(unsafe_code)]`, dependencias de navegador solo para `wasm32`) y añadirlo al workspace con
  `wasm-bindgen`, `wasm-bindgen-futures`, `js-sys`, `web-sys` y `web-time` en
  `[workspace.dependencies]`.

## Phase 2: Foundational

- [x] T004 Test primero: `crates/sinte-preset/tests/text_store.rs` (ida y vuelta, claves ajenas o no
  válidas ignoradas, errores de carga, límite de tamaño, nombre de la clave manda, errores del
  almacenamiento, igualdad). Implementar `TextStore` y `MemoryTextStore` en
  `crates/sinte-preset/src/text_store.rs` y `PresetLibraryOf::in_store` en `library.rs`;
  `dir()` devuelve `Option<&Path>` y `save()` no devuelve ruta. Ajustar `sinte-app` (Osc, Drums,
  Sampler, Studio).
- [x] T005 Test primero: `StreamRequest` en `crates/sinte-audio/src/cpal_backend.rs`
  (`default` conserva la configuración del dispositivo; `WEB` fija canales, frecuencia y búfer).
  Implementar `StreamRequest` y `start_output_requested`; `start_output_with` delega en ella. Feature
  `web = ["cpal/wasm-bindgen"]` y `web_time::Instant`.
- [x] T006 [P] `sinte-gui`: partes nativas bajo `not(target_arch = "wasm32")`, `pick_wav` sin diálogo en
  `wasm32`, y `SinteApp::set_midi_port`.

## Phase 3: Historia 1 - Abrir y tocar (P1) 🎯 MVP

- [x] T007 [US1] Tests de la parte pura de `sinte-web` (`audio_label`, `midi_port_label`,
  `seed_from_nanos`, prefijo de claves) y su implementación.
- [x] T008 [US1] `web/start.rs`: botón «Empezar», motor + audio con `StreamRequest::WEB` dentro del clic,
  `eframe::WebRunner` en el `<canvas>`, mensaje si no hay WebGL. `web/console.rs`: logs y pánicos a la
  consola. `web/app.rs`: `WebApp` envuelve `SinteApp`.
- [x] T009 [US1] `web/index.html` (portada, botón, estado, lienzo) y `scripts/build-web.sh`
  (comprueba la versión de `wasm-bindgen-cli` contra `Cargo.lock`).

## Phase 4: Historia 2 - MIDI (P2)

- [x] T010 [US2] `web/midi.rs`: `requestMIDIAccess` sin SysEx, todas las entradas, `onstatechange`,
  `parse_midi` → cola `rtrb` propia; nombres de puertos a la cabecera.

## Phase 5: Historia 3 - Presets (P2)

- [x] T011 [US3] `web/storage.rs`: `LocalStorage: TextStore` y `preset_library()` con el prefijo
  `sinte-osc/presets/`; sin almacenamiento ⇒ `None` (solo fábrica) y `preset_dir_unavailable`.

## Phase 6: Polish

- [x] T012 `make web` en el `Makefile`.
- [x] T013 Job `web` en `.github/workflows/ci.yml` (clippy para `wasm32`, build del sitio, artefacto).
- [x] T014 [P] README: sección «Sinte Osc en el navegador», crate en «Arquitectura» y spec en la tabla.
- [x] T015 [P] Constitución 1.2.0 → 1.3.0 (Principio V: tercera raíz de composición; Restricciones
  Técnicas: plataforma web) y `CLAUDE.md` (comando `make web`, regla de dependencias de navegador).
- [x] T016 Prueba de humo del sitio en un navegador simulado (quickstart, «Comprobación automática»).
- [ ] T017 Prueba manual en navegadores reales con WebGL y teclado MIDI (quickstart, «Comprobación
  manual»). Pendiente: el entorno de desarrollo no tiene navegador real.

## Siguientes pasos (fuera de esta spec)

- Sinte Drums en el navegador (mismo patrón; presets con otro prefijo).
- Sinte Sampler: carga de WAV con `<input type="file">` y arrastrar y soltar del navegador.
- Sinte Studio: proyectos en el navegador y reemplazo de los hilos.
- `AudioWorklet`, tamaño del `.wasm` (`wasm-opt`) y publicación del sitio (p. ej. GitHub Pages).
