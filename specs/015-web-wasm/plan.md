# Implementation Plan: Sinte Osc en el navegador (015)

**Branch**: `claude/sinte-wasm-cbpb6f` | **Date**: 2026-12-14 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/015-web-wasm/spec.md`

## Summary

Un crate nuevo, `sinte-web`, es la tercera raíz de composición (como `sinte-app` y `sinte-plugin`).
Compila a `wasm32-unknown-unknown` y une piezas que ya existen:

- **Motor**: `sinte_core::Engine` sin cambios.
- **Audio**: `sinte-audio` con el backend Web Audio de `cpal` (feature nueva `web`), pidiendo una
  configuración fija (`StreamRequest::WEB`).
- **Panel**: `sinte_gui::SinteApp` sin cambios de comportamiento, dentro de `eframe::WebRunner` sobre un
  `<canvas>`.
- **MIDI**: Web MIDI propio con `web-sys` (sin `midir`), que alimenta la misma cola `rtrb` de eventos.
- **Presets**: `PresetLibrary` gana un segundo almacenamiento, `TextStore`, que en el navegador es
  `localStorage`.

El sitio es estático: `index.html` + el módulo que genera `wasm-bindgen` + el `.wasm`.

## Technical Context

**Language/Version**: Rust 1.99.1 (`rust-toolchain.toml`), edición 2024; destino extra
`wasm32-unknown-unknown`

**Primary Dependencies**: las del workspace. Dependencias directas nuevas, solo para `wasm32` y solo en
`sinte-web` (y la feature `web` de `sinte-audio`): `wasm-bindgen`, `wasm-bindgen-futures`, `js-sys`,
`web-sys`, `web-time`. Todas estaban ya en `Cargo.lock` por `eframe`, `winit` y `cpal`; el único crate
nuevo en el árbol es `futures-channel` (lo trae `cpal/wasm-bindgen`). Herramienta de build:
`wasm-bindgen-cli` con la misma versión que `wasm-bindgen` en `Cargo.lock` (research R2).

**Storage**: `localStorage`, claves `sinte-osc/presets/<nombre>`, valor = JSON del preset (spec 005)

**Testing**: `cargo test` en nativo (parte pura de `sinte-web`, `TextStore`, `StreamRequest`),
`cargo clippy` para `wasm32`, build del sitio en CI y prueba de humo en un navegador simulado
(quickstart)

**Target Platform**: navegadores de escritorio con WebAssembly, WebGL y Web Audio; Web MIDI opcional

**Project Type**: sitio estático (WebAssembly) dentro del workspace

**Performance Goals**: la misma carga DSP que en escritorio; búfer de 1024 frames a 48 kHz (≈21 ms)

**Constraints**: Principio I en el callback de audio; sin `unsafe`; los builds nativos no cambian
(FR-1510)

**Scale/Scope**: un crate nuevo (~500 líneas), cambios pequeños en `sinte-preset`, `sinte-audio`,
`sinte-gui` y `sinte-app`

## Decisiones de bajo nivel fijadas (no negociables para los agentes)

| Tema | Decisión | Dónde |
|------|----------|-------|
| Raíz de composición | crate nuevo `sinte-web`, binario `sinte-osc-web` (`fn main`, sin exportaciones `#[wasm_bindgen]`) (R1) | `crates/sinte-web` |
| Dependencias de navegador | solo en `[target.'cfg(target_arch = "wasm32")'.dependencies]` de `sinte-web` y en la feature `web` de `sinte-audio` (R1) | `Cargo.toml` |
| Build | `cargo build --release --target wasm32-unknown-unknown` + `wasm-bindgen --target web`; sin `trunk` ni `wasm-pack` (R2) | `scripts/build-web.sh`, `make web` |
| Audio | `cpal` con feature `wasm-bindgen` (Web Audio, `AudioBufferSourceNode` en el hilo principal) (R3) | `sinte-audio` |
| Configuración de audio | `StreamRequest::WEB`: 2 canales, 48 000 Hz, 1024 frames (`WEB_AUDIO_*` en `constants.rs`) (R3) | `sinte-audio::cpal_backend` |
| Arranque | audio, MIDI y panel dentro del clic en «Empezar» (R4) | `sinte-web::web::start` |
| Tiempo | `web_time::Instant` en `sinte-audio` (en `wasm32`, `std::time::Instant` entra en pánico) (R5) | `sinte-audio::cpal_backend` |
| MIDI | Web MIDI con `web-sys`, `sysex: false`, todas las entradas, reenganche en `onstatechange`; mensajes con `parse_midi` de `sinte-core` a una cola `rtrb` propia (R6) | `sinte-web::web::midi` |
| Presets propios | trait `TextStore` en `sinte-preset`; `PresetLibrary::in_store(store, prefijo)`; misma validación de nombres y límite `MAX_PRESET_BYTES` (R7) | `sinte-preset::text_store`, `library.rs` |
| `localStorage` | `LocalStorage: TextStore`, pide `window.localStorage` en cada llamada (R7) | `sinte-web::web::storage` |
| Logs | `tracing-subscriber` sin hora ni ANSI, a la consola del navegador según el nivel; pánicos a `console.error` (R8) | `sinte-web::web::console` |
| Monitor de métricas | no hay hilo `monitor` en la web (sin hilos); el panel sigue leyendo `EngineMetrics` (R9) | — |
| Partes nativas de la GUI | `#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]` en `run_*`, iconos de ventana y diálogo de archivo (R10) | `sinte-gui` |
| Semilla | nanosegundos de `web_time::SystemTime` con `u64::try_from`, sin `as` (como `live_seed`) | `sinte-web` |
| Página | `web/index.html`: portada, botón, línea de estado, `<canvas id="sinte">`. Sus colores imitan el tema pero no son parte de la GUI `egui` (Principio IX no aplica al HTML) | `web/` |
| CI | job `web`: target `wasm32-unknown-unknown`, `wasm-bindgen-cli` con la versión del lock, clippy para `wasm32`, `scripts/build-web.sh`, artefacto `sinte-osc-web` (R11) | `.github/workflows/ci.yml` |

## Constitution Check

*GATE: verificado antes de la fase 0 y re-verificado tras la fase 1.*

| Principio | Cumplimiento | Estado |
|-----------|--------------|--------|
| I. Tiempo real | El callback es el mismo `AudioCallback` de escritorio; `cpal` lo llama desde el hilo principal del navegador con un búfer ya reservado. Los eventos llegan por `rtrb` y los parámetros por atómicos. | ✅ |
| II. Numérico | Sin cambios en el DSP. La semilla usa `u64::try_from` (sin `as`). | ✅ |
| III. Seguro | `#![forbid(unsafe_code)]` en `sinte-web`. Los presets del almacenamiento son entrada no confiable: mismo límite de tamaño, validación de nombre y parser que en disco. MIDI sin SysEx. | ✅ |
| IV. Test-first | Tests de `TextStore` y de la biblioteca en un almacenamiento; tests de `StreamRequest`; tests de la parte pura de `sinte-web`. La parte de navegador se prueba con el build del CI y la prueba de humo del quickstart. | ✅ |
| V. Capas / SOLID | Enmienda MINOR (v1.3.0): `sinte-web` es la tercera raíz de composición. `sinte-core` sigue sin E/S. O: el almacenamiento nuevo entra implementando `TextStore`. | ✅ (enmienda) |
| VI. Observabilidad | Mismos eventos de escritorio más `preset_store` y `gui_unavailable` ([contracts/web.md](contracts/web.md#eventos-de-log)). | ✅ |
| VII. Clean code | Constantes `WEB_AUDIO_*` con unidad en `constants.rs`. | ✅ |
| VIII. YAGNI | Solo Sinte Osc; sin `AudioWorklet`, PWA ni render en el navegador. | ✅ |
| IX. Interfaz | El panel es el mismo `SinteApp`; no hay widgets nuevos. | ✅ |
| Restricciones técnicas | Enmienda: nueva plataforma web (`wasm32`). Dependencias justificadas en research R1–R6. | ✅ (enmienda) |

## Project Structure

### Documentation (this feature)

```text
specs/015-web-wasm/
├── spec.md
├── plan.md                 # este archivo
├── research.md
├── quickstart.md
├── contracts/web.md        # página, almacenamiento, MIDI, audio y logs
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
crates/
├── sinte-web/                          # NUEVO: tercera raíz de composición
│   ├── Cargo.toml                      # deps de navegador solo para wasm32
│   └── src/ lib.rs (puro)  main.rs  web/{mod,start,app,midi,storage,console}.rs
├── sinte-preset/src/ text_store.rs (NUEVO)  library.rs (+ Location::Store)
│   tests/text_store.rs (NUEVO)
├── sinte-audio/ Cargo.toml (+ feature web)  src/cpal_backend.rs (+ StreamRequest)
├── sinte-core/src/constants.rs         # + WEB_AUDIO_*
├── sinte-gui/src/ lib.rs  app.rs (+ set_midi_port)  {drums,sampler,studio}/mod.rs  sampler/load.rs
└── sinte-app/src/ run.rs  {drums,sampler,studio}/run.rs   # PresetLibrary::dir() ahora es Option
web/index.html                          # NUEVO
scripts/build-web.sh                    # NUEVO
Makefile                                # + web
.github/workflows/ci.yml                # + job web
README.md                               # + «Sinte Osc en el navegador»
.specify/memory/constitution.md         # 1.2.0 → 1.3.0
CLAUDE.md                               # + comando y regla de sinte-web
```

**Structure Decision**: un crate nuevo, porque la web necesita su propio punto de entrada y sus propias
dependencias, y no deben llegar a `sinte-app` ni al plugin (FR-1510).

## Riesgos

1. **Latencia**: el backend de `cpal` agenda búferes desde el hilo principal; si la página se bloquea
   (pestaña en segundo plano, GC), puede haber cortes. Se acepta en esta versión; `AudioWorklet` queda
   fuera de alcance (R3).
2. **Prueba en navegador real**: el CI construye el sitio, pero no lo abre en un navegador con WebGL.
   La prueba manual del quickstart sigue siendo necesaria antes de publicar la versión web.
3. **Tamaño**: el `.wasm` de release ocupa unos 5 MB sin comprimir. Optimizarlo (`wasm-opt`, `opt-level`
   por perfil) queda como mejora posterior.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Tercera raíz de composición (enmienda V) | el navegador necesita su `main`, su MIDI y su almacenamiento | meterlo en `sinte-app` arrastraría `clap`, `midir` e hilos a `wasm32` y dependencias de navegador al binario nativo |
