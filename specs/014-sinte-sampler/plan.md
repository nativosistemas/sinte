# Implementation Plan: Sampler «Sinte Sampler» (014)

**Branch**: `014-sinte-sampler` | **Date**: 2026-12-13 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/014-sinte-sampler/spec.md`

## Summary

Sinte Sampler es un tercer instrumento en el mismo workspace, sin crates nuevos, con el mismo patrón
que Sinte Drums (spec 009):

- **DSP**: un módulo nuevo `sinte_core::sampler` reproduce un sample con interpolación lineal, regiones
  y loop con crossfade. Reutiliza `AdsrEnvelope`, `StereoFilter`, `Effects`, `Smoother`, `shaper` y
  `pitch`. La asignación de voces de `engine.rs` pasa a un módulo compartido, porque ahora tiene dos
  usuarios.
- **Carga del sample**: lectura, validación y decodificación del WAV en `sinte_preset::sampler`
  (crate con E/S). El audio decodificado llega al motor como `Arc<SampleBuffer>` por una cola `rtrb`.
  El sample viejo vuelve por una segunda cola para liberarse fuera del hilo de audio.
- **Resto del producto**: GUI, presets, plugin (tercera clase en la fábrica, `rs.sinte.sampler`),
  binario `sinte-sampler` y tipo de pista SAMPLER en el Studio. Todo sigue los patrones de las specs
  009 y 010.

## Technical Context

**Language/Version**: Rust 1.99.1 (`rust-toolchain.toml`), edición 2024

**Primary Dependencies**: las del workspace, más dos cambios justificados en [research.md](research.md):
`hound` (ya en el workspace) pasa también a `sinte-preset` (R3), y una dependencia nueva, `rfd` 0.18,
en `sinte-gui` para el diálogo de archivo (R8)

**Storage**: presets JSON en `<dir de presets>/sampler/`; estado del plugin y proyectos del Studio con
la **ruta** del sample (Q1); samples de fábrica incrustados en el binario

**Testing**: `cargo test` (unitarios, integración offline, proptest y corpus de WAV malformados),
`clack-host` en proceso (plugin), `assert_cmd` (CLI e2e), smoke de GUI y `criterion` (carga DSP)

**Target Platform**: Linux, Windows y macOS (igual que Sinte)

**Project Type**: desktop-app + plugin de audio (workspace multi-crate)

**Performance Goals**: 8 voces en un bloque de 512 frames por debajo del coste de Sinte con 8 voces
(SC-1408); un sample de 60 s listo en < 1 s (SC-1404); GUI a 60 fps solo mientras algo se mueve

**Constraints**: Principio I en `Sampler::render` y en `process`, incluida la sustitución del sample;
WAV ≤ 64 MiB y ≤ 60 s; frecuencia del sample 8–192 kHz; preset y estado ≤ 64 KiB; parámetros ≤ 64

**Scale/Scope**: 32 parámetros, 8 voces, 1 sample por instrumento, unas 4 kLOC nuevas

## Decisiones de bajo nivel fijadas (no negociables para los agentes)

| Tema | Decisión | Dónde |
|------|----------|-------|
| Ubicación | módulos nuevos en crates existentes; ningún crate nuevo (R1) | — |
| Parámetros | `SamplerParamId` (32), `ParamTable`, `ParamStoreOf<SamplerParamId>`; atómicos `f32` | `sinte-core::sampler::params` |
| Instantánea | `SamplerShared: ParamSource<Snapshot = SamplerParams>` | `sinte-core::sampler::shared` |
| Motor | `Sampler: Instrument<Params = SamplerParams>` | `sinte-core::sampler::engine` |
| Sample en memoria | `SampleBuffer` inmutable: `f32` entrelazado, 1 o 2 canales, `frames ≤ MAX_SAMPLE_FRAMES` (R2) | `sinte-core::sampler::buffer` |
| Entrega del sample | `rtrb` de capacidad 4 con `SampleSwap { buffer: Option<Arc<SampleBuffer>>, id: u64 }`; un solo productor, el lado no-RT (R4) | `sinte-core::sampler::swap` |
| Liberación | el motor nunca suelta la última referencia: cola de retiro `rtrb` (capacidad 4) de vuelta al lado no-RT; el motor solo saca un swap si hay hueco en la cola de retiro (R4) | `sinte-core::sampler::swap` |
| Posición en el sample | `u64` en punto fijo **Q32.32** (frame entero en los 32 bits altos); sin vuelta de ciclo (R5) | `sinte-core::phase` |
| Incremento | `2^((nota − ROOT + TRANSPOSE)/12 + FINE/1200) · sr_sample / sr_salida`, en `f64`; saturado a `[2⁻¹⁰, 2⁶]`; un único cast auditado a Q32.32 (R5) | `sinte-core::phase::sample_increment` |
| Casts | solo en `phase.rs` (`sample_increment`, `SamplePos::fraction`, `fraction_to_frame`) y `param_store.rs` | — |
| Interpolación | lineal entre `frame` y `frame + 1`, con `get()` (sin indexado sin comprobar); fuera del tramo = 0 | `sinte-core::sampler::voice` |
| Región | START, END, LOOP START, LOOP END en % → frames al empezar cada nota y en cada vuelta; corrección con `SampleRegion::new` (data-model) | `sinte-core::sampler::region` |
| Loop | salto `pos −= loop_len` al llegar a LOOP END; crossfade lineal antes de LOOP END con el tramo anterior a LOOP START (R6) | `sinte-core::sampler::voice` |
| Declick | fundido lineal de `SAMPLER_DECLICK_MS` = 3 ms: al llegar a END en ONE-SHOT, al re-disparar una voz, al robarla y al sustituir el sample. La voz tiene un lector principal y un lector de cola que se funde (R7) | `sinte-core::sampler::voice` |
| Voces | 8 (`MAX_VOICES`); elección con la función compartida `voice_alloc::pick` (la misma nota → libre → liberada más antigua → más antigua) | `sinte-core::voice_alloc` |
| Velocidad | ganancia `10^((v/127 − 1) · VELOCITY · 36 / 20)` | `sinte-core::sampler::engine` |
| Envolvente, filtro, efectos | `AdsrEnvelope` × 2 (amplitud y filtro), `StereoFilter`, `Effects`; mismos rangos que Sinte | reutilizados |
| Limitador | `shaper::soft_knee` en la salida, como en Sinte y Drums | `sinte-core::sampler::engine` |
| Eventos de nota | `NoteEvent` sin cambios, mismas colas `rtrb` (una por productor, capacidad 256) | `sinte-core::events` |
| Lectura del WAV | `hound`; antes de leer datos: tamaño del archivo (fd abierto), formato, canales, frecuencia y duración declarada; lectura acotada; valores no finitos ⇒ rechazo (R3) | `sinte-preset::sampler::wav` |
| Carga | `SampleLoader`: hilo `sample-loader` para cargas desde la GUI; carga síncrona en el render, en `state.load` del plugin y al abrir un proyecto del Studio; el mismo hilo vacía la cola de retiro (R4) | `sinte-preset::sampler::loader` |
| Vista de la onda | `SampleOverview`: 512 pares mín./máx. calculados al cargar, en el hilo `sample-loader` | `sinte-preset::sampler::overview` |
| Referencia al sample | `{"path": "<ruta absoluta UTF-8>"}`, `{"factory": "<id>"}` o `null` (Q1, R9) | `sinte-preset::sampler::format` |
| Samples de fábrica | 4 WAV propios en `assets/samples/` (generados con `sinte render`), incrustados con `include_bytes!` (R10) | `sinte-preset::sampler::factory` |
| Presets | `SamplerFormat: PresetFormat`; formato `sinte-sampler-preset` v1; `PresetLibrary<SamplerFormat>`, `PresetBar<SamplerFormat>` | `sinte-preset::sampler` |
| GUI | `SamplerApp` en `sinte-gui::sampler`; layout en `layout/sampler.rs`; lienzo base 1120 × 720 | `sinte-gui` |
| Widget nuevo | `WaveView`, solo visualización (ver la justificación abajo) | `sinte-gui::widgets::wave` |
| Diálogo de archivo | `rfd::FileDialog::pick_file` (filtro `.wav`), modal, en el hilo de la GUI (R8) | `sinte-gui::sampler::load` |
| Arrastrar y soltar | app: `egui` `dropped_files`; plugin: no disponible en esta spec (R8) | `sinte-gui::sampler` |
| Binario | `[[bin]] name = "sinte-sampler"`, `src/bin/sinte-sampler.rs` + módulo `sampler/` (cli, run, render) | `sinte-app` |
| Plugin | tercer descriptor `rs.sinte.sampler` en la misma fábrica y el mismo bundle | `sinte-plugin::sampler` |
| Studio | `TrackKind::Sampler`; cada ranura tiene un `Sampler` y sus colas de swap/retiro; `Sound::Sampler(SamplerPreset)` en el proyecto | `sinte-core::studio`, `sinte-preset::studio` |

### Justificación del widget `WaveView` (Principio IX)

El panel SAMPLE tiene que mostrar la forma de onda del sample con cuatro marcas verticales (START, END,
LOOP START, LOOP END) y el tramo de loop sombreado. Ningún widget existente dibuja una serie de datos:
`Meter` muestra un solo nivel, `Timeline` (spec 010) dibuja clips sobre una rejilla de compases y
`WaveIcon` es un icono fijo de forma de onda.

`WaveView` solo muestra: no tiene zona interactiva, así que no entra en `hit_rects()` ni en el test de
24 × 24. Las marcas se mueven con sus perillas (FR-1451). Usa solo tokens de `theme.rs`: `CONTROL` de
fondo, `TEXT_DIM` para la onda, el acento del módulo para las marcas y una versión translúcida del
acento para el tramo de loop. El contraste de las marcas (≥ 3:1) entra en el test de contraste
existente. El botón LOAD reutiliza `Button`, y el nombre, la información y los errores del sample usan
las etiquetas de texto que ya existen.

## Constitution Check

*GATE: verificado antes de la fase 0 y re-verificado tras la fase 1.*

| Principio | Cumplimiento | Estado |
|-----------|--------------|--------|
| I. Tiempo real | El sample llega ya decodificado como `Arc` por `rtrb` (mover un `Arc` no reserva). El motor nunca suelta la última referencia: la devuelve por la cola de retiro y solo acepta un swap si hay hueco para devolver el anterior. Voces en un array fijo, lecturas con `get()`, sin `Box` ni `dyn`. Test de contrato con contador de reservas que incluye sustituciones de sample durante el render. El sample se reserva fuera del hilo de audio con el stream en marcha y viaja por colas SPSC de capacidad fija: es el mismo patrón que la `Song` de la spec 010 (`Box<Song>` de ida y vuelta), que cumple la intención del principio (ninguna reserva ni liberación en el hilo de audio). | ✅ |
| II. Numérico | `f32` en muestras. Posición Q32.32 en `u64` (tipo nuevo, fijado aquí y en el data-model), con sus casts en `phase.rs`. Frecuencias y relaciones en `f64`. Parámetros saneados por `ParamSpec`. | ✅ |
| III. Seguro | Sin `unsafe`. El WAV es entrada no confiable: límites de 64 MiB y 60 s comprobados antes de leer datos, lectura acotada, rechazo de formatos no admitidos y de valores no finitos, corpus de archivos malformados y proptest sobre bytes aleatorios. Los mensajes al usuario muestran solo el nombre del archivo, no la ruta. Límites: 64 KiB por preset y estado, `MAX_SAMPLE_FRAMES`, colas de capacidad fija. | ✅ |
| IV. Test-first | Unitarios de posición, región, loop, interpolación, voces y WAV; integración offline (tono, determinismo, crossfade, swap); proptest de salida acotada; corpus de WAV; contrato del plugin con `clack-host`; e2e del CLI; smoke de GUI. Cobertura de `sinte-core` ≥ 85 %, con `sampler` dentro. | ✅ |
| V. Capas / SOLID | `sinte-core` no hace E/S: recibe `SampleBuffer` ya construido. La E/S y la decodificación van en `sinte-preset`. Dirección de capas intacta. O: el motor nuevo implementa `Instrument`. DRY: `voice_alloc` compartido por `Engine` y `Sampler`. | ✅ |
| VI. Observabilidad | `EngineMetrics` reutilizado. Eventos nuevos en [contracts/logging-events.md](contracts/logging-events.md). El audio no registra logs; el estado de la carga se publica en un atómico (`sample_id`). | ✅ |
| VII. Clean code | Constantes con unidad en `constants.rs` ([core-api](contracts/core-api.md#constantes-nuevas-constantsrs)); `pedantic` + `missing_docs`. | ✅ |
| VIII. YAGNI | Solo lo de la spec: un sample, interpolación lineal, sin streaming. `voice_alloc` y la tercera clase del plugin tienen usuarios reales. Arrastrar y soltar en el plugin queda fuera hasta que `egui-baseview` lo permita (R8). | ✅ |
| IX. Interfaz | Mismo tema, rejilla e interacción. Un widget nuevo de solo visualización, justificado arriba. El test de un control por parámetro, sin solapes y ≥ 24 × 24 se extiende a `SamplerApp`; LOAD entra en `hit_rects()`. | ✅ |
| Restricciones técnicas | Una dependencia nueva (`rfd`), justificada en R8 y sujeta a `cargo-deny` en la tarea de spike. | ✅ (pendiente de T001) |

Re-verificación tras la fase 1 (data-model + contratos): sin cambios. 32 parámetros ≤ 64. Ninguna
decisión exige enmendar la constitución. La posición Q32.32 no es un acumulador de fase (no da la
vuelta), así que no contradice el Principio II, y sus conversiones viven en `phase.rs`, como pide
`CLAUDE.md`.

## Project Structure

### Documentation (this feature)

```text
specs/014-sinte-sampler/
├── spec.md
├── plan.md                 # este archivo
├── research.md             # fase 0
├── data-model.md           # fase 1
├── quickstart.md           # fase 1
├── contracts/
│   ├── core-api.md         # API de sinte_core::sampler, voice_alloc y phase
│   ├── sample-loading.md   # WAV admitidos, límites, errores, SampleLoader
│   ├── cli.md              # sinte-sampler play | render | presets | devices
│   ├── plugin.md           # «Sinte Sampler» CLAP/VST3
│   ├── preset-format.md    # sinte-sampler-preset v1 + estado del plugin + pista del Studio
│   └── logging-events.md
├── checklists/requirements.md
└── tasks.md                # fase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
assets/samples/                       # NUEVO: 4 WAV de fábrica (generados con sinte render)
crates/
├── sinte-core/src/
│   ├── phase.rs                      # + SamplePos (Q32.32), sample_increment, fraction_to_frame
│   ├── voice_alloc.rs                # NUEVO: elección de voz compartida (Engine y Sampler)
│   ├── engine.rs                     # usa voice_alloc (sin cambio de comportamiento)
│   ├── constants.rs                  # + constantes SAMPLE_* y SAMPLER_*
│   ├── studio/shared.rs  engine.rs   # + TrackKind::Sampler y ranura con Sampler
│   └── sampler/                      # NUEVO
│       ├── mod.rs  params.rs  shared.rs  buffer.rs  swap.rs
│       ├── region.rs  voice.rs  engine.rs
│   tests/ sampler_pitch.rs  sampler_loop.rs  sampler_swap.rs  sampler_properties.rs
│          instrument_contract.rs (+ Sampler)
│   benches/ sampler.rs
├── sinte-preset/
│   ├── Cargo.toml                    # + hound
│   ├── src/sampler/                  # NUEVO
│   │   ├── mod.rs  wav.rs  loader.rs  overview.rs  format.rs  factory.rs
│   ├── src/studio/format.rs          # + Sound::Sampler
│   └── tests/wav_corpus.rs  tests/fixtures/wav/   # NUEVO: corpus de WAV válidos y malformados
├── sinte-gui/
│   ├── Cargo.toml                    # + rfd
│   ├── src/layout/sampler.rs         # NUEVO
│   ├── src/widgets/wave.rs           # NUEVO: WaveView
│   ├── src/sampler/ mod.rs  app.rs  load.rs  panels/{sample,playback,amp,filter,effects,output}.rs   # NUEVO
│   └── src/studio/                   # EDIT de pistas SAMPLER
├── sinte-app/
│   ├── Cargo.toml                    # + [[bin]] sinte-sampler
│   ├── src/bin/sinte-sampler.rs      # NUEVO
│   ├── src/sampler/ cli.rs  run.rs  render.rs   # NUEVO
│   └── tests/sampler_cli_e2e.rs      # NUEVO
└── sinte-plugin/src/
    ├── entry.rs                      # tercer descriptor
    └── sampler/ mod.rs  plugin.rs  params.rs  state.rs  extensions.rs   # NUEVO
    tests/ sampler_host.rs            # NUEVO
Makefile                              # + sampler-run, sampler-render, sampler-smoke
.github/workflows/ci.yml              # + smoke de GUI de sinte-sampler
README.md                             # + sección Sinte Sampler
```

**Structure Decision**: módulos nuevos dentro de los seis crates existentes (R1), como en la spec 009.
El DSP queda dentro del gate de cobertura de `sinte-core` sin tocar el `Makefile`.

## Riesgos y orden recomendado

1. **T001 (spike)**: `rfd` 0.18 en los tres sistemas, también dentro del editor del plugin (en macOS,
   el diálogo debe abrirse en el hilo principal), y `cargo deny check` con la dependencia nueva. Si
   falla, plan B (R8): sin diálogo de archivo; la carga queda en arrastrar y soltar (app) y en un campo
   de ruta. El plan B exige actualizar FR-1417 y FR-1454 de la spec.
2. Refactor de `voice_alloc` primero, con las pruebas de Sinte en verde y sin tocarlas.
3. `SampleBuffer` + WAV + DSP + render (US1, US2, US3, US4, US5 y US6: el MVP offline). Después la GUI,
   los presets, el plugin y, al final, la pista del Studio (US9).
4. **Memoria**: un sample estéreo de 60 s a 192 kHz ocupa unos 88 MiB en `f32`. Con 8 pistas SAMPLER
   en el Studio, el peor caso ronda 700 MiB. Se acepta y se documenta en el README; no se añaden
   límites nuevos sin cambiar la spec.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| — (ninguna) | — | — |
