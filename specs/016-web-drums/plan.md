# Implementation Plan: Sinte Drums en el navegador (016)

**Branch**: `claude/project-thread-zcvsxj` | **Date**: 2026-12-15 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/016-web-drums/spec.md`

## Summary

`sinte-web` (spec 015) pasa de un programa a varios. Lo común (portada, clic en «Empezar», audio, MIDI,
`localStorage`, consola, arranque de `eframe`) se queda en `web/start.rs`, `web/app.rs`,
`web/midi.rs`, `web/storage.rs` y `web/console.rs`; cada programa tiene un módulo corto que monta su
motor y su panel (`web/osc.rs`, `web/drums.rs`) y un binario propio.

- **Motor**: `sinte_core::drums::DrumMachine` sin cambios, con `DrumShared` como fuente de parámetros.
- **Audio**: `start_output_requested` con `StreamRequest::WEB`, igual que Sinte Osc.
- **Panel**: `sinte_gui::drums::DrumsApp` sin cambios de comportamiento, dentro de `WebApp<P: Panel>`,
  que actualiza la cabecera cuando llegan los puertos MIDI.
- **MIDI**: el mismo Web MIDI de la spec 015.
- **Kits**: `PresetLibraryOf<DrumKitFormat>::in_store` con `localStorage` y el prefijo
  `sinte-drums/kits/`.

El sitio queda con una portada y una carpeta por programa.

## Technical Context

**Language/Version**: Rust 1.99.1 (`rust-toolchain.toml`), edición 2024; destino extra
`wasm32-unknown-unknown`

**Primary Dependencies**: ninguna nueva (research R1)

**Storage**: `localStorage`, claves `sinte-drums/kits/<nombre>`, valor = JSON del kit (spec 009)

**Testing**: `cargo test` en nativo (parte pura de `sinte-web`), `cargo clippy` para `wasm32`, build del
sitio en CI y prueba manual del quickstart

**Target Platform**: navegadores de escritorio con WebAssembly, WebGL y Web Audio; Web MIDI opcional

**Project Type**: sitio estático (WebAssembly) dentro del workspace

**Performance Goals**: la misma carga DSP que en escritorio; búfer de 1024 frames a 48 kHz (≈21 ms)

**Constraints**: Principio I en el callback de audio; sin `unsafe`; los builds nativos no cambian

**Scale/Scope**: ~150 líneas nuevas en `sinte-web`, un método en `sinte-gui`, páginas y script

## Decisiones de bajo nivel fijadas (no negociables para los agentes)

| Tema | Decisión | Dónde |
|------|----------|-------|
| Un binario por programa | `sinte-osc-web` (`src/main.rs`) y `sinte-drums-web` (`src/bin/sinte-drums-web.rs`); cada uno llama a `web::<programa>::main` (R2) | `crates/sinte-web` |
| Arranque común | `start::boot(programa, launch)`: logs, botón «Empezar», `launch(&Document)` dentro del clic. `start::run_panel` oculta la portada y arranca `eframe` con cualquier `P: Panel` (R2) | `sinte-web::web::start` |
| Panel web | trait `Panel { show, set_midi_port }` implementado para `SinteApp` y `DrumsApp`; `WebApp<P>` lo envuelve (R2) | `sinte-web::web::app` |
| Estado inicial de Drums | SEQ = 1, sin transporte del anfitrión, como `new_shared` de `sinte-app` (FR-918) | `sinte-web::web::drums` |
| Kits propios | `storage::library::<F>(prefijo)` genérico; prefijo `DRUMS_KIT_KEY_PREFIX = "sinte-drums/kits/"` (R3) | `sinte-web::{lib, web::storage}` |
| Sitio | `index.html` (portada) + `style.css` en la raíz; `<programa>/index.html`, `style.css`, `icon.png`, `<binario>.js`, `<binario>_bg.wasm` (R4) | `web/`, `scripts/build-web.sh` |
| Build | `cargo build --release -p sinte-web --bins --target wasm32-unknown-unknown` + `wasm-bindgen --target web` por binario (R4) | `scripts/build-web.sh` |
| CI | job `web`: clippy `wasm32` de `sinte-web` (lib y binarios), `scripts/build-web.sh`, artefactos `sinte-web`, `sinte-osc-web`, `sinte-drums-web` (R5) | `.github/workflows/ci.yml` |
| Log | `app_started` gana el campo `program` (`osc`, `drums`); `preset_store` gana `prefix` | [contracts/web.md](contracts/web.md) |

## Constitution Check

*GATE: verificado antes de la fase 0 y re-verificado tras la fase 1.*

| Principio | Cumplimiento | Estado |
|-----------|--------------|--------|
| I. Tiempo real | El callback es el mismo `AudioCallback` con `DrumMachine`; eventos por `rtrb` (una cola por productor), parámetros por atómicos de `DrumShared`. | ✅ |
| II. Numérico | Sin cambios en el DSP. | ✅ |
| III. Seguro | `#![forbid(unsafe_code)]` en `sinte-web`. Los kits del almacenamiento pasan por el mismo límite, validación de nombre y parser que en disco. MIDI sin SysEx. | ✅ |
| IV. Test-first | Tests de la parte pura (prefijos separados, mensaje nativo). Lo que solo corre en el navegador se valida con el build del CI y el quickstart. | ✅ |
| V. Capas / SOLID | `sinte-web` sigue siendo la tercera raíz de composición; depende de las mismas capas. O: un programa nuevo es un módulo y un binario, no un `match` en el arranque. | ✅ |
| VI. Observabilidad | Mismos eventos; `app_started.program` distingue el programa. | ✅ |
| VII. Clean code | Sin constantes numéricas nuevas. | ✅ |
| VIII. YAGNI | Solo Drums; sin export ni reloj MIDI. | ✅ |
| IX. Interfaz | El panel es el mismo `DrumsApp`; no hay widgets nuevos. | ✅ |
| Restricciones técnicas | Enmienda PATCH (v1.3.1): la plataforma web cubre Sinte Osc y Sinte Drums. | ✅ (enmienda) |

## Project Structure

### Documentation (this feature)

```text
specs/016-web-drums/
├── spec.md
├── plan.md                 # este archivo
├── research.md
├── quickstart.md
├── contracts/web.md        # sitio, almacenamiento de kits y logs
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
crates/
├── sinte-web/
│   ├── Cargo.toml                      # + [[bin]] sinte-drums-web
│   └── src/ lib.rs (+ DRUMS_KIT_KEY_PREFIX, native_hint)  main.rs
│       bin/sinte-drums-web.rs (NUEVO)
│       web/ mod.rs  start.rs (común)  app.rs (Panel, WebApp<P>)  storage.rs (genérico)
│            osc.rs (NUEVO, sale de start.rs)  drums.rs (NUEVO)  midi.rs  console.rs
└── sinte-gui/src/drums/app.rs          # + DrumsApp::set_midi_port
web/ index.html (portada)  style.css (NUEVO)  osc.html (antes index.html)  drums.html (NUEVO)
scripts/build-web.sh                    # varios programas
Makefile  .github/workflows/ci.yml  README.md  CLAUDE.md
.specify/memory/constitution.md         # 1.3.0 → 1.3.1
```

**Structure Decision**: se queda un solo crate web con un binario por programa. Un crate por programa
repetiría el arranque, el MIDI y el almacenamiento; un solo binario para todos obligaría a cada página
a descargar los motores de todos los programas.

## Riesgos

1. **Temporización del secuenciador**: los pasos se cuentan en el callback (muestras), así que el tempo
   es exacto; pero el backend de `cpal` agenda búferes desde el hilo principal y una pestaña en segundo
   plano puede cortar el audio (riesgo 1 de la spec 015).
2. **Prueba en navegador real**: el CI construye el sitio pero no lo abre con WebGL; la prueba manual del
   quickstart sigue siendo necesaria.
3. **Tamaño**: cada `.wasm` de release ocupa varios MB; optimizarlo sigue pendiente (spec 015).

## Complexity Tracking

Sin violaciones nuevas.
