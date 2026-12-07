# Implementation Plan: Estudio «Sinte Studio» (010)

**Branch**: `010-sinte-studio` | **Date**: 2026-11-15 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/010-sinte-studio/spec.md`

## Summary

Sinte Studio es un tercer producto del workspace, sin crates ni dependencias nuevas. El motor del estudio
(`sinte_core::studio::StudioEngine`) implementa `Instrument`: contiene 8 ranuras con un `Engine` y un
`DrumMachine` ya creados, una mezcla con suavizado y limitador, el transporte en divisiones de negra y un
metrónomo. El arreglo (clips con notas) se compila fuera del hilo de audio a una `Song` (eventos ordenados por
pista) que viaja al audio por una cola `rtrb` de `Box<Song>`; la `Song` vieja vuelve por otra cola para
soltarse en la GUI (el audio nunca libera memoria). Las notas en vivo que llegan a la pista seleccionada se
graban: el motor las publica con su posición en una tercera cola, y la GUI construye la toma y, al parar,
el clip. El proyecto se guarda en JSON (`sinte-preset::studio`), la GUI vive en `sinte-gui::studio` e incrusta
`SinteApp` y `DrumsApp` para editar el sonido, y el binario `sinte-studio` es un tercer `[[bin]]` de
`sinte-app` (vivo, `render` y `devices`).

## Technical Context

**Language/Version**: Rust 1.99.1 (`rust-toolchain.toml`), edición 2024

**Primary Dependencies**: las del workspace, sin dependencias nuevas: `cpal`, `midir`, `egui`/`eframe`,
`rtrb`, `serde_json`, `hound`, `clap`, `tracing`

**Storage**: proyectos JSON en `<dir de datos>/projects/`; WAV exportados junto a ellos

**Testing**: `cargo test` (unitarios, integración offline, proptest), `assert_cmd` (CLI e2e), smoke de GUI

**Target Platform**: Linux, Windows y macOS

**Project Type**: desktop-app (workspace multi-crate)

**Performance Goals**: 8 pistas sonando en un bloque de 512 frames a 48 kHz por debajo del presupuesto
(SC-1005); GUI a 60 fps mientras corre el cursor

**Constraints**: Principio I en `StudioEngine::render`; temporización con 0 frames de error (SC-1001);
exportación ≤ 30 min + 30 s de cola; proyecto ≤ 4 MiB; 8 pistas, 512 compases, 256 clips, 65 536 notas

**Scale/Scope**: 8 ranuras, 35 parámetros de mezcla/transporte, unas 4–5 kLOC nuevas

## Decisiones de bajo nivel fijadas (no negociables para los agentes)

| Tema | Decisión | Dónde |
|------|----------|-------|
| Ubicación | módulos nuevos en crates existentes; ningún crate nuevo (R1) | — |
| Tiempo musical | `u64` en *ticks*, `TICKS_PER_BEAT = 960`, 4/4 fijo (R2) | `sinte-core::studio::time` |
| Tick → frame | ancla `(frame, ticks f64)`, frame del evento = `frames_until_ceil` (cast auditado de la spec 009); re-ancla al cambiar el tempo | `studio::transport` |
| Frame → tick | `ticks_at` con un único cast auditado nuevo (`floor`, saturado) | `studio::time` |
| Parámetros | `StudioParamId` (35: VOLUME/PAN/MUTE/SOLO × 8, MASTER, TEMPO, METRO) en `ParamStoreOf` | `studio::params` |
| Ranuras | `[TrackSlot; 8]` creadas antes del stream, cada una con `Engine` **y** `DrumMachine`; tipo en `AtomicU8` (vacía/SINTE/DRUMS); cambiar de tipo = `AllNotesOff` (R3) | `studio::engine`, `studio::shared` |
| Arreglo → audio | `Song` compilada en la GUI, `rtrb<Box<Song>>` (capacidad 4) ida y vuelta; el audio solo acepta una `Song` si hay hueco para devolver la vieja (`peek`) (R4) | `studio::song` |
| Notas al cambiar la `Song` | bitset de 128 notas por pista sonando desde la `Song`; al cambiarla se sueltan y se busca el cursor | `studio::engine` |
| Entrada en vivo | colas `NoteEvent` sin cambios (una por productor); el motor las envía a la pista seleccionada (`AtomicU8`) y suelta la anterior al cambiar | `studio::engine` |
| Grabación | `rtrb<RecorderMessage>` (capacidad 4096): `Started{track,tick}`, `Note{tick,event}`, `Stopped{tick}`; posición = la del inicio del bloque | `studio::recorder` |
| Toma → clip | `Take` en la GUI: inicio = compás de `Started`, fin = compás que contiene `Stopped`, notas cerradas al parar | `studio::take` |
| Transporte | `AtomicBool` play/record pedidos; `AtomicU64` locate pedido (`u64::MAX` = nada); posición y estado publicados por el audio | `studio::shared` |
| Bloques | `StudioEngine::render` trocea el bloque en el próximo evento de cualquier pista: exacto al frame | `studio::engine` |
| DRUMS + transporte | `DrumMachine::set_host_transport(HostTransport::new(..))` antes de cada trozo | `studio::engine` |
| Mezcla | VOLUME lineal 0–2 (Decibels), PAN con `pan_gains`, `Smoother` de 10 ms, SOLO/MUTE como en la caja; MASTER con `soft_knee` | `studio::engine` |
| Metrónomo | seno de 25 ms con caída exponencial, 1 760 Hz en el tiempo 1 y 880 Hz en el resto; solo si `METRO` y no en render | `studio::metronome` |
| Medidores | picos por pista en `AtomicU32` (bits de `f32`) en `StudioShared`; métricas por ranura para el panel incrustado | `studio::shared` |
| Historial | `History<Arrangement>` acotado a 64 estados | `studio::history` |
| Proyecto | formato `sinte-studio-project` v1; sonidos incrustados con los formatos de preset existentes (R5) | `sinte-preset::studio` |
| Biblioteca | `ProjectLibrary` en `<dir de datos>/projects`, mismos nombres válidos que los presets | `sinte-preset::studio` |
| GUI | `StudioApp` en `sinte-gui::studio`; lienzo 1280 × 760; vista ARRANGE o EDIT (panel incrustado) | `sinte-gui` |
| Widget nuevo | `Timeline` (regla, carriles, clips, cursor; ver abajo) | `sinte-gui::widgets::timeline` |
| Teclado | piano de Sinte en pistas SINTE, `A`–`K` en DRUMS, `espacio` PLAY/STOP, `R` REC, `Ctrl+Z/Shift+Z/D`, `Supr` (R6) | `sinte-gui::studio::keys` |
| Exportación en la GUI | función inyectada (`Exporter`) que corre en un hilo; resultado por `mpsc` | `sinte-gui::studio`, `sinte-app::studio` |
| Binario | `[[bin]] sinte-studio` + módulo `studio/` (cli, run, render) | `sinte-app` |
| Semilla | render: `STUDIO_RENDER_SEED` fija; ranura `i` usa `seed ^ i` | `studio::engine` |

### Justificación del widget `Timeline` (Principio IX)

La línea de tiempo dibuja una regla de compases, una fila por pista con clips de ancho variable y un cursor
que se mueve, y convierte clics y arrastres en compases y negras. Ninguno de los cinco widgets existentes
representa una magnitud continua en horizontal ni objetos que se arrastran. `Timeline` usa solo tokens de
`theme.rs` (`DISPLAY_BG`, `DISPLAY_GRID`, `TEXT`, `TEXT_DIM` y el acento de cada tipo de pista) y sus
conversiones `tick ↔ x` son funciones puras con tests. Los demás controles del estudio (transporte, M/S,
EDIT, proyecto) reutilizan `Button`, `Knob` y `meter`.

## Constitution Check

| Principio | Cumplimiento | Estado |
|-----------|--------------|--------|
| I. Tiempo real | Ranuras y motores creados antes del stream; búferes en arrays fijos; la `Song` llega en `Box` y vuelve sin soltarse en el audio; colas `rtrb` de capacidad fija; sin logs ni locks. | ✅ |
| II. Numérico | `f32` en muestras; ticks `u64`; `f64` en la conversión; un cast nuevo auditado (`ticks_at`) y reutilización de `frames_until_ceil`. | ✅ |
| III. Seguro | Sin `unsafe`. Proyecto validado en la frontera (`from_json`), límites de tamaño, clips, notas y compases; nombres validados como los presets. | ✅ |
| IV. Test-first | Unitarios (tiempo, arreglo, toma, historial, compilación), integración offline (temporización de 10 min, determinismo, mezcla), proptest (salida acotada), e2e del CLI, smoke de GUI. | ✅ |
| V. Capas / SOLID | Sin dependencias nuevas; `sinte-core` sin E/S; la GUI no conoce `hound` (exportador inyectado). `StudioEngine` implementa `Instrument` y reutiliza `AudioProcessor`. | ✅ |
| VI. Observabilidad | `EngineMetrics` reutilizado; eventos en [contracts/logging-events.md](contracts/logging-events.md). | ✅ |
| VII. Clean code | Constantes `STUDIO_*` con unidad en `constants.rs`; `pedantic` + `missing_docs`. | ✅ |
| VIII. YAGNI | Solo D1–D3; sin bucle, piano roll, audio de entrada ni plugins. | ✅ |
| IX. Interfaz | Mismo tema, rejilla e interacción; un widget nuevo justificado; tests de solape y tamaño de los controles fijos. | ✅ |

## Project Structure

### Documentation (this feature)

```text
specs/010-sinte-studio/
├── spec.md  plan.md  research.md  data-model.md  quickstart.md  tasks.md
├── contracts/ core-api.md  cli.md  project-format.md  logging-events.md
└── checklists/requirements.md
```

### Source Code (repository root)

```text
crates/
├── sinte-core/src/
│   ├── constants.rs                      # + STUDIO_*
│   └── studio/                           # NUEVO
│       ├── mod.rs  time.rs  params.rs  arrangement.rs  take.rs  history.rs
│       ├── song.rs  recorder.rs  shared.rs  transport.rs  metronome.rs  engine.rs
│   tests/ studio_timing.rs  studio_properties.rs
├── sinte-preset/src/studio/ mod.rs  format.rs  library.rs          # NUEVO
├── sinte-gui/src/
│   ├── layout/studio.rs                  # NUEVO
│   ├── widgets/timeline.rs               # NUEVO
│   └── studio/ mod.rs  app.rs  keys.rs  project_bar.rs  panels/{transport,tracks,mixer}.rs   # NUEVO
└── sinte-app/
    ├── Cargo.toml                        # + [[bin]] sinte-studio
    ├── src/bin/sinte-studio.rs           # NUEVO
    ├── src/studio/ mod.rs  cli.rs  run.rs  render.rs   # NUEVO
    └── tests/studio_cli_e2e.rs           # NUEVO
Makefile                                  # + studio-run, studio-smoke
README.md                                 # + sección Sinte Studio
```

**Structure Decision**: módulos nuevos dentro de cuatro crates existentes (R1); `sinte-audio` y
`sinte-plugin` no cambian.

## Riesgos y orden recomendado

1. Núcleo offline primero (tiempo, arreglo, `Song`, motor, render): es el MVP verificable sin pantalla.
2. Formato de proyecto y CLI `render` (exportación determinista).
3. Modo en vivo y GUI (transporte, pistas, mezcla, línea de tiempo, grabación, edición incrustada).
4. Riesgo: coste de 8 `Engine` + 8 `DrumMachine`. Las ranuras vacías no se renderizan y cada ranura solo
   renderiza el motor de su tipo.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| — (ninguna) | — | — |
