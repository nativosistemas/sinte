# Implementation Plan: Caja de ritmos «Sinte Drums» (009)

**Branch**: `009-sinte-drums` | **Date**: 2026-11-15 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/009-sinte-drums/spec.md`

## Summary

Sinte Drums es un segundo instrumento en el mismo workspace, sin crates nuevos. El DSP de 8 percusiones
sintetizadas y un secuenciador de 16 pasos exacto a la muestra viven en `sinte_core::drums` y reutilizan
`Noise`, `Svf`, `Smoother`, `phase` y `shaper`. El audio, la GUI, los presets y el plugin se generalizan
con cuatro traits que tienen tipo por defecto (`ParamTable`, `ParamSource::Snapshot`, `Instrument` y
`PresetFormat`), así que Sinte compila y suena igual. El binario `sinte-drums` es un segundo `[[bin]]` de
`sinte-app`, y el plugin «Sinte Drums» es una segunda clase en la fábrica de `sinte-plugin`.

## Technical Context

**Language/Version**: Rust 1.99.1 (`rust-toolchain.toml`), edición 2024

**Primary Dependencies**: las del workspace, sin dependencias nuevas: `cpal`, `midir`, `egui`/`eframe`,
`rtrb`, `clack-plugin`/`clack-extensions`, `clap-wrapper`, `egui-baseview`, `serde_json`, `hound`,
`clap`, `tracing`

**Storage**: kits JSON en `<dir de presets>/drums/` y estado del plugin en el proyecto del DAW

**Testing**: `cargo test` (unitarios, integración offline, proptest), `clack-host` en proceso
(plugin), `assert_cmd` (CLI e2e), smoke de GUI y `criterion` (carga DSP)

**Target Platform**: Linux, Windows y macOS (igual que Sinte)

**Project Type**: desktop-app + plugin de audio (workspace multi-crate)

**Performance Goals**: 8 pistas sonando en un bloque de 512 frames por debajo del coste de Sinte con
8 voces (SC-904, medido con `criterion`); GUI a 60 fps mientras se mueve el indicador

**Constraints**: Principio I en `DrumMachine::render` y en `process`; temporización con 0 frames de
error (SC-901 y SC-906); render ≤ 60 s + 30 s de cola; kit ≤ 64 KiB; parámetros ≤ 64 (máscara de edición)

**Scale/Scope**: 8 pistas, 62 parámetros, 16 patrones × 8 × 16 pasos, unas 4–5 kLOC nuevas

## Decisiones de bajo nivel fijadas (no negociables para los agentes)

| Tema | Decisión | Dónde |
|------|----------|-------|
| Ubicación | módulos nuevos en crates existentes; ningún crate nuevo (research R1) | — |
| Parámetros | `DrumParamId` (62), `ParamTable`, `ParamSpec<Id>`, `ParamStore<Id>`; atómicos `f32` como en Sinte | `sinte-core::params`, `::drums::params` |
| Instantánea | `ParamSource::Snapshot`; `DrumShared` → `DrumParams` | `sinte-core::param_store`, `::drums::shared` |
| Motor | trait `Instrument`, implementado por `Engine` y `DrumMachine` | `sinte-core::instrument` |
| Voces | `enum DrumVoice` con 6 variantes (los hats comparten tipo y los toms también); sin `Box` ni `dyn` en RT | `sinte-core::drums::voices` |
| Pasos | `PatternBank` = `[AtomicU32; 128]`, 2 bits por paso, `Relaxed` (R6) | `sinte-core::drums::pattern` |
| Reloj propio | ancla `(u64 frame, u64 paso)` + `F` en `f64`, cálculo absoluto con `round_half_even` (R4) | `sinte-core::drums::sequencer` |
| Reloj del anfitrión | `HostTransport` saneado, frame = ceil, re-sincronización si \|Δ\| > 1 frame (R5) | `sinte-core::drums::sequencer` |
| Swing | retraso de los pasos pares (1-based) = `(swing − 0.5) · 2 · F` | `sinte-core::drums::sequencer` |
| Cambio de patrón | en espera hasta el paso 0 del compás siguiente; parado, inmediato; gana el último | `sinte-core::drums::sequencer` |
| Disparo | exacto al frame: el secuenciador da «frames hasta el próximo paso» y el motor trocea el bloque | `sinte-core::drums::machine` |
| Velocidad | `10^((v/127 − 1) · 36/20)`; secuenciador `v = 100`; acento × `(1 + ACCENT)` (R8) | `sinte-core::drums::machine` |
| Declick | fundido lineal de 3 ms al re-disparar y en el choke CH → OH | `sinte-core::drums::voices` |
| Limitador | `shaper::soft_knee` en la salida | `sinte-core::drums::machine` |
| Ruido | una instancia por pista; semilla = `seed ^ track_index` (determinista) | `sinte-core::drums::voices` |
| Casts | solo en `phase.rs`, `param_store.rs` y una función auditada nueva `drums::sequencer::frames_until` | — |
| Eventos de nota | `NoteEvent` sin cambios, por las mismas colas `rtrb` (una por productor, capacidad 256) | `sinte-core::events` |
| PLAY/STOP (app) | `AtomicBool play_request`, aplicado al inicio del bloque siguiente | `sinte-core::drums::shared` |
| Indicador | `AtomicU8 now_step` / `now_pattern` escritos por el audio | `sinte-core::drums::shared` |
| Procesador | `AudioProcessor<I: Instrument, P: ParamSource<Snapshot = I::Params>>`; bloque de 64 frames | `sinte-audio::processor` |
| Presets | trait `PresetFormat`; `PresetLibrary<F>`, `PresetBar<F>`; formato `sinte-drums-kit` v1 (R9) | `sinte-preset::{format, drums}`, `sinte-gui::preset_bar` |
| Kits de fábrica | `Init` (vacío), `808 Basic`, `Boom Bap`, `House`, `Electro` | `sinte-preset::drums::factory` |
| GUI | `DrumsApp` en `sinte-gui::drums`; layout propio en `layout/drums.rs`; lienzo base 1120 × 760 | `sinte-gui` |
| Widget nuevo | `StepCell` (ver la justificación abajo) | `sinte-gui::widgets::step` |
| Teclado | `A S D F G H J K` → pistas 1–8; `espacio` → PLAY/STOP (R10) | `sinte-gui::drums::keys` |
| Binario | `[[bin]] name = "sinte-drums"`, `src/bin/sinte-drums.rs` + módulo `drums/` (cli, run, render) | `sinte-app` |
| Plugin | fábrica con 2 descriptores (`rs.sinte.sinte`, `rs.sinte.drums`), mismo bundle (R3; plan B documentado) | `sinte-plugin::{entry, drums/}` |
| Transporte CLAP | se lee en `process` y en eventos de transporte → `HostTransport::new` | `sinte-plugin::drums::transport` |

### Justificación del widget `StepCell` (Principio IX)

La rejilla necesita 128 celdas de tres estados que muestren su estado (apagado, normal, acento) y si son
el paso en curso, con un clic que avanza al siguiente estado.

- `Button` dibuja un glifo y no tiene estado visible.
- `Segmented` es una elección exclusiva entre varias opciones dentro de un control, y 128 de ellos con
  3 segmentos no caben en la rejilla (24 × 24 mínimo por zona).

`StepCell` usa solo tokens de `theme.rs`: `CONTROL` (apagado), el acento de la pista (normal), `TEXT`
sobre acento (acento) y un borde `TEXT_DIM` para el paso en curso. Su contraste se prueba con el test de
contraste existente. MUTE, SOLO, SEQ, PLAY, CLEAR, COPY y PASTE reutilizan los botones de estado que ya
existen (como HOLD).

## Constitution Check

*GATE: verificado antes de la fase 0 y re-verificado tras la fase 1.*

| Principio | Cumplimiento | Estado |
|-----------|--------------|--------|
| I. Tiempo real | `DrumMachine` sin reservas: voces en un array fijo, `enum` sin `Box`, pasos en atómicos, bloque en pila. `process` del plugin igual que en la spec 008. Test de contrato con contador de reservas para los dos instrumentos. | ✅ |
| II. Numérico | `f32` en muestras; reloj `u64` + `f64`; fase Q0.32 de `phase.rs`; un único cast nuevo, auditado, en `frames_until`; parámetros saneados por `ParamSpec`. | ✅ |
| III. Seguro | Sin `unsafe` nuevo (la entrada multi-plugin se escribe con la API segura de `clack`; si no se puede, plan B con enmienda). Entrada saneada: `HostTransport::new`, `from_json` del kit, `pattern_for_note`. Límites: 64 KiB, 60 s + 30 s, 16 patrones. | ✅ (pendiente de T001) |
| IV. Test-first | Unitarios por voz, reloj y banco; integración offline (temporización de 10 min, determinismo); proptest; contrato del plugin con `clack-host`; e2e del CLI; smoke de GUI. Cobertura de `sinte-core` ≥ 85 %, con `drums` dentro. | ✅ |
| V. Capas / SOLID | Sin crates ni dependencias nuevas; dirección de capas intacta. O: el motor nuevo implementa `Instrument` en vez de bifurcar `AudioProcessor`. I: traits pequeños. | ✅ |
| VI. Observabilidad | `EngineMetrics` reutilizado; eventos en [contracts/logging-events.md](contracts/logging-events.md); el audio no registra logs. | ✅ |
| VII. Clean code | Constantes con unidad en `constants.rs` ([core-api](contracts/core-api.md#constantes-nuevas-constantsrs)); `pedantic` + `missing_docs`. | ✅ |
| VIII. YAGNI | Las 4 generalizaciones tienen 2 usuarios reales cada una; nada fuera de la spec. | ✅ |
| IX. Interfaz | Mismo tema, rejilla e interacción. Un widget nuevo, justificado arriba. Test de un control por parámetro, sin solapes y ≥ 24 × 24, extendido a `DrumsApp`. | ✅ |

Re-verificación tras la fase 1 (data-model + contratos): sin cambios. 62 parámetros ≤ 64. Ninguna
decisión de diseño exige enmendar la constitución, salvo el plan B de R3, que solo aplica si T001 falla.

## Project Structure

### Documentation (this feature)

```text
specs/009-sinte-drums/
├── spec.md
├── plan.md                 # este archivo
├── research.md             # fase 0
├── data-model.md           # fase 1
├── quickstart.md           # fase 1
├── contracts/
│   ├── core-api.md         # traits generalizados + API de sinte_core::drums
│   ├── cli.md              # sinte-drums play | render | presets | devices
│   ├── plugin.md           # «Sinte Drums» CLAP/VST3
│   ├── preset-format.md    # sinte-drums-kit v1 + estado del plugin
│   └── logging-events.md
├── checklists/requirements.md
└── tasks.md                # fase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/
├── sinte-core/src/
│   ├── instrument.rs                 # NUEVO: trait Instrument
│   ├── params.rs  param_store.rs     # ParamTable, ParamSpec<Id>, ParamStore<Id>, ParamSource::Snapshot
│   ├── engine.rs                     # impl Instrument for Engine
│   ├── constants.rs                  # + constantes DRUM_*
│   └── drums/                        # NUEVO
│       ├── mod.rs  track.rs  params.rs  pattern.rs  shared.rs
│       ├── sequencer.rs  machine.rs
│       └── voices/ mod.rs  kick.rs  snare.rs  clap.rs  hat.rs  tom.rs  rim.rs
│   tests/ drums_timing.rs  drums_properties.rs  drums_render.rs  instrument_contract.rs
│   benches/ drums.rs
├── sinte-audio/src/ processor.rs  cpal_backend.rs   # genéricos sobre Instrument
├── sinte-preset/src/
│   ├── format.rs  library.rs         # PresetFormat, PresetLibrary<F>
│   └── drums/ mod.rs  format.rs  factory.rs        # NUEVO
├── sinte-gui/src/
│   ├── preset_bar.rs                 # PresetBar<F>
│   ├── layout.rs → layout/mod.rs + layout/drums.rs
│   ├── widgets/step.rs               # NUEVO: StepCell
│   └── drums/ mod.rs  app.rs  keys.rs  panels/{sequencer,grid,instruments,mix,output}.rs   # NUEVO
├── sinte-app/
│   ├── Cargo.toml                    # + [[bin]] sinte-drums
│   ├── src/bin/sinte-drums.rs        # NUEVO
│   ├── src/drums/ cli.rs  run.rs  render.rs      # NUEVO
│   └── tests/drums_cli_e2e.rs        # NUEVO
└── sinte-plugin/src/
    ├── lib.rs  entry.rs              # entrada con 2 plugins (antes SinglePluginEntry)
    └── drums/ mod.rs  plugin.rs  params.rs  state.rs  transport.rs  editor.rs   # NUEVO
    tests/ drums_host.rs              # NUEVO
Makefile                              # + drums-run, drums-render, drums-smoke
README.md                             # + sección Sinte Drums
```

**Structure Decision**: módulos nuevos dentro de los seis crates existentes (research R1). El compilador
sigue imponiendo la dirección de capas del Principio V y el gate de cobertura de `sinte-core` cubre el
DSP nuevo sin cambios en el `Makefile`.

## Riesgos y orden recomendado

1. **T001 (spike)**: entrada con dos plugins en `clack` 0.2 + `clap-wrapper` 0.3. Si falla, se aplica el
   plan B (R3) antes de seguir con el plugin. El resto del trabajo no depende de esto.
2. Generalizaciones (R2) primero, con las pruebas de Sinte en verde y sin tocarlas.
3. DSP + secuenciador + render (US1–US4: el MVP offline), después la GUI, después los presets y al final
   el plugin con transporte.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| — (ninguna) | — | — |
