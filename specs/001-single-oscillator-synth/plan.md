# Implementation Plan: Sintetizador de un oscilador (Sinte Osc)

**Branch**: `001-single-oscillator-synth` | **Date**: 2026-11-05 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/001-single-oscillator-synth/spec.md`

## Summary

Sintetizador monofónico de un oscilador en Rust. El DSP vive en un crate puro (`sinte-core`) sin E/S,
determinista y testeable offline. Un crate de audio (`sinte-audio`) conecta el motor con el dispositivo
(`cpal`) y MIDI (`midir`) respetando las reglas de tiempo real. La GUI (`sinte-gui`, `egui`) dibuja un
panel inspirado en la referencia y solo habla con el core mediante atómicos y una cola SPSC. El binario
(`sinte-app`) es la raíz de composición: CLI, logging, monitor de métricas y render offline a WAV.

## Technical Context

**Language/Version**: Rust 1.99.1 (fijado en `rust-toolchain.toml`), edición 2024

**Primary Dependencies**: `cpal` 0.18 (audio), `midir` 0.11 (MIDI), `eframe`/`egui` 0.37 (GUI),
`rtrb` 0.4 (cola SPSC RT-safe), `tracing` 0.1 + `tracing-subscriber` 0.3 (logs), `clap` 4 (CLI),
`hound` 3.5 (WAV), `thiserror` 2 / `anyhow` 1 (errores)

**Storage**: N/A (sin presets en esta versión; solo escritura de WAV en render offline)

**Testing**: `cargo test` (unit + integración), `proptest` 1 (propiedades DSP), `assert_cmd` 2 (e2e CLI),
`criterion` 0.8 (benchmarks), `cargo-llvm-cov` (cobertura)

**Target Platform**: Linux (ALSA/PulseAudio/PipeWire), Windows (WASAPI), macOS (CoreAudio)

**Project Type**: desktop-app (workspace Cargo multi-crate)

**Performance Goals**: bloque de 512 frames en < 50 µs; GUI a 60 fps; 0 reservas en el callback

**Constraints**: callback sin alloc/locks/logs/panics; salida finita y en `[-1, 1]`; render ≤ 60 s

**Scale/Scope**: 1 oscilador, 1 voz, 10 parámetros, ~2–3 kLOC

## Decisiones de bajo nivel fijadas (no negociables para los agentes)

| Tema | Decisión | Dónde |
|------|----------|-------|
| Tipo de muestra | `f32`; frame estéreo `StereoFrame { l: f32, r: f32 }` | `sinte-core::frame` |
| Fase | `u32` Q0.32 por canal (L y R independientes para detune estéreo) | `sinte-core::phase` |
| Incremento de fase | `f64` → `u32` con `round()` en `phase::increment_for` (único cast auditado) | `sinte-core::phase` |
| Fase → `[0,1)` | `(phase >> 8) as f32 * 2^-24` (24 bits exactos en mantisa, nunca 1.0) | `sinte-core::phase` |
| Antialiasing | PolyBLEP de 2 muestras en cuadrada, pulso (25 %) y sierra | `sinte-core::polyblep` |
| Ruido | xorshift64* con semilla explícita (determinista) | `sinte-core::noise` |
| Suavizado | one-pole, τ = 10 ms, snap a destino si `|Δ| < 1e-6` | `sinte-core::smoother` |
| Envolvente | lineal ataque 5 ms / release 30 ms, legato sin retrigger | `sinte-core::envelope` |
| Pan | ley de potencia constante (−3 dB al centro) | `sinte-core::engine` |
| Comunicación GUI→audio (parámetros) | `[AtomicU32; N]` con bits de `f32`, `Ordering::Relaxed` | `sinte-core::param_store` |
| Comunicación GUI/MIDI→audio (notas) | una cola `rtrb` SPSC **por productor**, capacidad 256 | `sinte-core::events` |
| Bloque interno | el callback se procesa en trozos de 64 frames sobre un búfer en pila | `sinte-audio::processor` |
| Formatos de dispositivo | `f32`, `i16`, `u16` vía `cpal::FromSample<f32>` | `sinte-audio::cpal_backend` |
| Mapa de canales | 1 canal = `(L+R)/2`; 2 = L,R; >2 = L,R + silencio | `sinte-audio::channel_map` |
| Métricas | atómicos en `EngineMetrics`; el monitor (hilo no-RT) loguea cada N s | `sinte-core::metrics`, `sinte-audio::monitor` |
| Hilos | main (GUI), audio (cpal), MIDI (midir), monitor (std::thread) | `sinte-app::main` |

## Constitution Check

*GATE: verificado antes de Phase 0 y re-verificado tras Phase 1.*

| Principio | Cumplimiento en el diseño | Estado |
|-----------|---------------------------|--------|
| I. Tiempo real | Callback sin alloc (búfer en pila de 64 frames, colas pre-dimensionadas), sin locks (atómicos + rtrb), sin logs (métricas atómicas), sin `unwrap` (lint `clippy::unwrap_used` = deny) | ✅ |
| II. Contratos numéricos | Tabla anterior + `data-model.md`; casts solo en `phase.rs` y `param_store.rs` | ✅ |
| III. Seguridad | `forbid(unsafe_code)` en los 4 crates; validación en frontera (`RenderRequest`, `ParamStore::set`, `parse_midi`); límites (60 s, 256 eventos, 16 notas); `cargo-deny` + `cargo-audit` + gitleaks en CI; no sobrescribe archivos sin `--force` | ✅ |
| IV. Test-first / pirámide | Unit en cada módulo del core, proptest de invariantes, integración del motor offline y del procesador, e2e del binario | ✅ |
| V. SOLID / modular | Capas `core ← audio, gui ← app`; traits `Shape`, `ParamSource`, `NoteSink`; GUI no conoce cpal | ✅ |
| VI. Observabilidad | `tracing` pretty/json, eventos con nombre estable, `EngineMetrics` + monitor | ✅ |
| VII. Clean code | `clippy::pedantic`, `missing_docs`, constantes con unidad en `constants.rs` | ✅ |
| VIII. YAGNI | Sin presets, sin polifonía, sin plugin | ✅ |

Sin violaciones → la tabla de Complexity Tracking queda vacía.

## Project Structure

### Documentation (this feature)

```text
specs/001-single-oscillator-synth/
├── spec.md
├── plan.md              # este archivo
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── core-api.md      # API pública de sinte-core (traits y tipos de frontera)
│   ├── cli.md           # contrato de la línea de comandos
│   └── logging-events.md# eventos de log y métricas (nombres y campos estables)
├── checklists/
│   └── requirements.md
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
Cargo.toml                 # workspace + [workspace.lints]
rust-toolchain.toml  deny.toml  rustfmt.toml  clippy.toml  Makefile
crates/
├── sinte-core/            # DSP puro, sin E/S
│   ├── src/
│   │   ├── lib.rs  constants.rs  frame.rs  phase.rs  pitch.rs
│   │   ├── polyblep.rs  noise.rs  waveform.rs  smoother.rs  envelope.rs
│   │   ├── note_stack.rs  events.rs  params.rs  param_store.rs
│   │   ├── oscillator.rs  engine.rs  metrics.rs
│   ├── tests/             # integración: engine_render.rs, properties.rs
│   └── benches/engine.rs
├── sinte-audio/           # cpal + midir + monitor (no-RT)
│   ├── src/ lib.rs  error.rs  processor.rs  channel_map.rs  cpal_backend.rs  midi.rs  monitor.rs
│   └── tests/processor_contract.rs
├── sinte-gui/             # egui: tema, widgets y app
│   └── src/ lib.rs  app.rs  theme.rs  keyboard.rs  format.rs
│       └── widgets/ mod.rs  knob.rs  vslider.rs  wave_selector.rs  badge.rs  paint.rs
└── sinte-app/             # binario `sinte`: composición, CLI, logging, render
    ├── src/ main.rs  cli.rs  logging.rs  render.rs  run.rs
    └── tests/cli_e2e.rs
.github/
├── workflows/ ci.yml  release.yml
└── dependabot.yml
```

**Structure Decision**: workspace multi-crate para hacer cumplir por el compilador la dirección de
dependencias del Principio V (el core no puede importar cpal/egui porque no los declara).

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| — | — | — |
