# Implementation Plan: Voz cantada «Sinte Voz» (022)

**Branch**: `022-sinte-voz` | **Date**: 2026-12-17 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/022-sinte-voz/spec.md`

## Summary

Sinte Voz es el quinto programa del workspace. No agrega crates nuevos y sigue el mismo patrón que
Sinte Drums (spec 009) y Sinte Sampler (spec 014):

- **Texto** (`sinte_core::singer::{lyric, syllable, g2p}`): funciones puras que convierten la letra en
  sílabas y fonemas del español por reglas, sin diccionario. El yeísmo se resuelve al cantar, según
  DIALECT (R6).
- **Canto en dos capas** (R2): un `Articulator` decide qué fonema suena, la altura y la intensidad, y
  entrega un `VoiceFrame` cada 32 frames a un `VoiceBackend`. El único motor de esta spec es
  `FormantBackend`: fuente glotal KLGLOTT88 con aire, jitter y shimmer (R3), cascada de 5 `Svf` para
  la rama sonora y rama paralela de ruido para la fricación (R4), con los formantes del español
  rioplatense (R5). La spec 023 podrá sumar un motor de banco de voz sin tocar el resto.
- **Tiempos** (R7, R8): la vocal cae en el tiempo de la nota y las consonantes de ataque van antes.
  En el Studio y en el render, las notas se agendan con 500 ms de anticipación. En vivo, el ataque
  se comprime.
- **Resto del producto**: panel con el campo de letra (widget nuevo `LyricField`), presets, binario
  `sinte-voz` (`play`, `render`, `phonemes`, `presets`), pista VOZ en el Studio con letra por clip y
  tres herramientas MCP. El render del CLI y el del MCP pasan por el render del estudio (R10).

## Technical Context

**Language/Version**: Rust 1.99.1 (`rust-toolchain.toml`), edición 2024

**Primary Dependencies**: las del workspace, sin dependencias nuevas (R6: normalización Unicode a
mano para los pocos casos que hacen falta)

**Storage**: presets JSON en `<presets>/voz/`; partituras JSON (ruta libre en el CLI,
`<carpeta>/voz/scores/` en el MCP); la letra de cada clip dentro del proyecto del Studio

**Testing**: `cargo test` (unitarios de texto con la tabla de ≥ 200 palabras, integración offline con
medición de afinación y formantes por LPC dentro del test, proptest), `assert_cmd` (CLI e2e), tests de
protocolo de `sinte-mcp`, smoke de GUI y `criterion` (carga DSP)

**Target Platform**: Linux, Windows y macOS (igual que Sinte). Plugin y web: fuera de alcance

**Project Type**: desktop-app + CLI + servidor MCP (workspace multi-crate)

**Performance Goals**: una voz con efectos por debajo del 10 % de un núcleo a 48 kHz con bloques de
128 frames (SC-2207); análisis de una letra de 4096 caracteres en menos de 5 ms (fuera del audio)

**Constraints**: Principio I en `Singer::render`, `schedule` y en todo lo que alcanza el articulador
y el motor; letra ≤ 4096 caracteres y ≤ 2048 sílabas; partitura ≤ 2048 notas y ≤ 64 KiB; parámetros
≤ 64

**Scale/Scope**: 23 parámetros, 1 voz, 31 fonemas, 4 presets de fábrica, unas 5 kLOC nuevas

## Decisiones de bajo nivel fijadas (no negociables para los agentes)

| Tema | Decisión | Dónde |
|------|----------|-------|
| Ubicación | módulos nuevos en crates existentes; ningún crate nuevo; identificadores `singer`, producto «Sinte Voz», clave de pista `"voz"` (R1) | — |
| Capas | `Articulator` → `VoiceFrame` → `VoiceBackend`; `Singer<B: VoiceBackend = FormantBackend>`, despacho estático, sin `dyn` ni `Box` en el audio (R2) | `sinte-core::singer` |
| Parámetros | `SingerParamId` (23), `ParamTable`, `ParamStoreOf<SingerParamId>`; los de ADSR, efectos y salida reutilizan la spec de `ParamId` (como en el sampler) | `sinte-core::singer::params` |
| Instantánea | `SingerShared: ParamSource<Snapshot = SingerParams>` + `current_syllable: AtomicU32` | `sinte-core::singer::shared` |
| Texto | `Lyric` validada en la frontera; `analyze` → `LyricAnalysis`; reglas de [lyric-syntax](contracts/lyric-syntax.md); sin E/S, sin dependencias nuevas | `sinte-core::singer::{lyric, syllable, g2p}` |
| Sílaba en el audio | `Syllable` `Copy` de tamaño fijo (8 fonemas); `SungSyllable` = `Syllable` o `Melisma` | `sinte-core::singer::syllable` |
| Yeísmo | `Phone::Yeismo` se realiza como `Yod` (NEUTRO) o `Zh` (RIOPLATENSE) en el articulador según DIALECT (R6) | `sinte-core::singer::articulator` |
| Control | `VoiceFrame` cada `SINGER_CONTROL_FRAMES` = 32 frames; dentro del frame, frecuencias y amplitudes suavizadas con `Smoother` | `sinte-core::singer::articulator` |
| Fuente | KLGLOTT88: fase Q0.32 con `phase.rs`, `f0` en `f64` saturada a [50, 1600] Hz; OQ 0,40–0,80 según TENSION; TL de un polo; `poly_blep` en el cierre; aire = `Noise` × fase abierta; jitter 0,4 % y shimmer 0,3 dB por periodo (R3) | `sinte-core::singer::glottal` |
| Tracto | 5 `Svf` en cascada (salida LP, `q = F/BW`); rama de fricación con 2 `Svf` BP + paso alto; nasales sin antiformantes (R4) | `sinte-core::singer::formant` |
| Tabla de fonemas | tabla `const` de objetivos por `Phone` ([data-model](data-model.md#fonemas)); vocales de R5 | `sinte-core::singer::phones` |
| Casts | solo en `phase.rs` (incremento de fase de la fuente) y `param_store.rs`; el `Svf` ya hace su único cast en `svf_gain` | — |
| Tiempos | vocal en el inicio de la nota; ataque antes, ≤ `MAX_ONSET_LEAD_MS`, comprimido en proporción; coda al final; `MIN_VOWEL_MS` (R7) | `sinte-core::singer::timing` |
| Agenda | `Singer::schedule(SungNote, due_in)`; array fijo de 16 ordenado por `due_in`; si se llena, descarta la más lejana y cuenta `dropped_events` (R8) | `sinte-core::singer::engine` |
| Ventana del Studio | `SINGER_LOOKAHEAD_MS` = 500 > 250 + bloque máximo; cursor de agenda por pista; `clear_schedule` al saltar, hacer loop o parar (R8) | `sinte-core::studio::engine` |
| Letra en vivo | `Box<LyricSheet>` por `LyricLink` (rtrb ida y retiro, capacidad 2); cursor en el motor; RESET como comando de la misma cola (R9) | `sinte-core::singer::link` |
| Letra en el Studio | `Clip.lyric: Option<Lyric>`; reparto al compilar la `Song`; `Song.lyrics` paralela a los eventos (R9) | `sinte-core::studio::{arrangement, song}` |
| Salida | mono del motor → PAN → VOLUME → `Effects` → `shaper::soft_knee` | `sinte-core::singer::engine` |
| Eventos de nota | `NoteEvent` sin cambios; mismas colas `rtrb` (una por productor, capacidad 256) | `sinte-core::events` |
| Determinismo | `Noise` con semilla fija por render (`reset(seed)`); ningún valor depende del reloj ni del tamaño de bloque | — |
| Presets | `SingerFormat: PresetFormat`; `sinte-voz-preset` v1; `PresetLibrary<SingerFormat>`, `PresetBar<SingerFormat>`; 4 de fábrica | `sinte-preset::singer` |
| Partitura | `sinte-voz-score` v1 → proyecto de una pista VOZ → `sinte_preset::studio::render` (R10) | `sinte-preset::singer::score` |
| Proyecto | `TrackKind::Singer` (clave `"voz"`), `Sound::Singer`, `AutoTarget::Singer` (`voz:<clave>`), `"lyric"` en el clip; `PROJECT_FORMAT_VERSION` sigue en 1 (R9) | `sinte-preset::studio::format` |
| GUI | `SingerApp` en `sinte-gui::singer`; layout en `layout/singer.rs`; lienzo base 1120 × 720 como el sampler | `sinte-gui` |
| Widget nuevo | `LyricField` (ver la justificación abajo) | `sinte-gui::widgets::lyric` |
| Binario | `[[bin]] name = "sinte-voz"`, `src/bin/sinte-voz.rs` + módulo `singer/` (`cli`, `run`, `render`, `phonemes`) | `sinte-app` |
| MCP | `voz_save_preset`, `voz_save_score`, `voz_render` en `tools/voz.rs`; entran en `TOOLS` y en el contrato de la 020 | `sinte-mcp` |

### Justificación del widget `LyricField` (Principio IX)

Sinte Voz necesita que el usuario escriba texto libre y que vea, mientras canta, qué sílaba suena.
Ningún widget existente admite texto: `PresetBar` usa un desplegable y un campo de nombre de una
línea que no se puede resaltar por partes. `LyricField` tiene dos estados:

- **Edición**: `egui::TextEdit` multilínea (hasta 4 líneas visibles), con colores, tipografía y radio
  de `theme.rs` (`CONTROL` de fondo, `TEXT` para el texto, el acento del módulo para el cursor).
- **Canto**: las sílabas separadas con `·`; la actual, con fondo del acento del módulo, y las ya
  cantadas, en `TEXT_DIM`. El contraste del resaltado (texto ≥ 4,5:1) entra en el test de contraste
  existente.

Tiene zona interactiva: entra en `hit_rects()` del módulo LETRA y en el test de 24 × 24. RESET
reutiliza `Button`. Los avisos de la letra usan las etiquetas de texto que ya existen. En el Studio,
el mismo widget edita la letra del clip seleccionado dentro del panel EDIT.

## Constitution Check

*GATE: verificado antes de la fase 0 y re-verificado tras la fase 1.*

| Principio | Cumplimiento | Estado |
|-----------|--------------|--------|
| I. Tiempo real | El texto se analiza fuera del audio. Al audio llegan `Syllable` `Copy` de tamaño fijo, la `LyricSheet` como `Box` por `rtrb` con cola de retiro (patrón de la `Song` y del `SampleSwap`) y la `Song` con su tabla de letras ya reservada. La agenda es un array fijo. El motor reserva sus filtros y su ruido en `new`. El test de contrato con contador de reservas incluye agendas, hojas nuevas y RESET durante el render. Sin `unwrap`, `expect` ni indexado sin comprobar (`get()` en la tabla de fonemas y en la sílaba). | ✅ |
| II. Numérico | Muestras `f32`; fase de la fuente glotal `u32` Q0.32; `f0` y frecuencias de formantes en `f64` hasta `svf_gain`, que hace el único cast. Parámetros saneados por `ParamSpec`. La `f0` y los formantes se saturan a sus rangos. | ✅ |
| III. Seguro | Sin `unsafe`. La letra, la partitura, el preset y el proyecto son entradas no confiables: límites de caracteres, sílabas, notas y bytes comprobados en la frontera; caracteres desconocidos descartados con aviso; proptest sobre texto aleatorio (nunca entra en pánico ni excede los límites). Los mensajes no muestran rutas. La letra no se registra por encima de `DEBUG`. | ✅ |
| IV. Test-first | Tabla de silabeo y G2P (≥ 200 palabras); unitarios de tiempos, articulador y fuente; integración offline (afinación ±5 cents, F1/F2 ±10 % por LPC, vocal en el tiempo de la nota, determinismo, bloques); proptest de salida acotada; e2e del CLI; tests de protocolo del MCP; smoke de GUI. Cobertura de `sinte-core` ≥ 85 % con `singer` dentro. | ✅ |
| V. Capas / SOLID | `sinte-core` no hace E/S: recibe texto y notas. Formatos en `sinte-preset`. Dirección de capas intacta; `sinte-mcp` sigue dependiendo solo de `sinte-core` y `sinte-preset`. O: el instrumento implementa `Instrument`; el motor implementa `VoiceBackend`. S: texto, tiempos, articulación, fuente y tracto en módulos separados. DRY: reutiliza `Svf`, `Smoother`, `Noise`, `poly_blep`, `phase`, `AdsrEnvelope`, `Effects`, `shaper`. | ✅ |
| VI. Observabilidad | `EngineMetrics` reutilizado (`active_voices`, `dropped_events` para la agenda llena). Eventos nuevos en [contracts/logging-events.md](contracts/logging-events.md). El audio no registra logs. | ✅ |
| VII. Clean code | Constantes con unidad en `constants.rs` ([data-model](data-model.md#constantes-nuevas-sinte-coresrcconstantsrs)); `pedantic` + `missing_docs`. | ✅ |
| VIII. YAGNI | Solo lo de la spec: un dialecto con dos variantes, una voz, un motor. El trait `VoiceBackend` tiene un solo implementador, pero separa dos responsabilidades que se prueban por separado desde la primera tarea (R2), y el usuario ya pidió que la 023 conviva con la 022. No hay parámetro ENGINE hasta la 023. | ✅ |
| IX. Interfaz | Mismo tema, rejilla e interacción. Un widget nuevo con zona interactiva, justificado arriba. El test de un control por parámetro, sin solapes y ≥ 24 × 24 se extiende a `SingerApp`; `LyricField` y RESET entran en `hit_rects()`. | ✅ |
| Restricciones técnicas | Ninguna dependencia nueva. | ✅ |

Re-verificación tras la fase 1 (data-model y contratos): sin cambios. 23 parámetros ≤ 64. Ninguna
decisión exige enmendar la constitución.

### Precisiones a la spec (sin cambiar su alcance)

- FR-2201 lista `/` para el corte manual. El ejemplo de la Historia 1 (`ca-sa`) usa un guion
  dentro de la palabra. El contrato [lyric-syntax](contracts/lyric-syntax.md) admite los dos: un `-`
  pegado a letras corta sílabas y un `-` suelto es melisma.
- FR-2207 deja abierta la topología del tracto: se fija cascada para la rama sonora y paralelo para
  la fricación (R4).

## Project Structure

### Documentation (this feature)

```text
specs/022-sinte-voz/
├── spec.md
├── plan.md                 # este archivo
├── research.md             # fase 0
├── data-model.md           # fase 1
├── quickstart.md           # fase 1
├── contracts/
│   ├── core-api.md         # API de sinte_core::singer y cambios del Studio
│   ├── lyric-syntax.md     # signos, silabeo, G2P y casos de prueba
│   ├── file-formats.md     # sinte-voz-preset, sinte-voz-score y cambios del proyecto
│   ├── cli.md              # sinte-voz play | render | phonemes | presets | devices
│   ├── mcp-tools.md        # voz_save_preset, voz_save_score, voz_render
│   └── logging-events.md
├── escucha/                # partituras y resultados de la prueba de escucha (SC-2204)
└── tasks.md                # fase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/
├── sinte-core/src/
│   ├── constants.rs                  # + constantes SINGER_*, GLOTTAL_*, etc.
│   ├── singer/                       # NUEVO
│   │   ├── mod.rs  params.rs  shared.rs  link.rs
│   │   ├── lyric.rs  syllable.rs  g2p.rs  phones.rs     # texto y fonemas
│   │   ├── timing.rs  articulator.rs                    # tiempos y control
│   │   ├── backend.rs  glottal.rs  formant.rs           # VoiceBackend y FormantBackend
│   │   └── engine.rs                                    # Singer: Instrument
│   ├── studio/shared.rs  engine.rs   # + TrackKind::Singer, ranura con Singer, agenda
│   ├── studio/arrangement.rs  song.rs  automation.rs   # + letra del clip, Song.lyrics, AutoTarget::Singer
│   tests/ singer_syllables.rs  singer_g2p.rs  singer_pitch.rs  singer_formants.rs
│          singer_render.rs  singer_expression.rs  singer_properties.rs
│          instrument_contract.rs (+ Singer)
│          fixtures/silabeo.tsv
│   benches/ singer.rs
├── sinte-preset/src/
│   ├── singer/ mod.rs  format.rs  factory.rs  score.rs  # NUEVO
│   ├── studio/format.rs              # + Sound::Singer, "lyric" en el clip
│   └── tests/ singer_studio.rs  singer_score.rs         # NUEVO
├── sinte-gui/src/
│   ├── layout/singer.rs              # NUEVO
│   ├── widgets/lyric.rs              # NUEVO: LyricField
│   ├── singer/ mod.rs  app.rs  panels/{lyric,source,tract,expression,amp,effects,output}.rs   # NUEVO
│   └── studio/                       # + VOZ, EDIT con letra del clip
├── sinte-app/
│   ├── Cargo.toml                    # + [[bin]] sinte-voz
│   ├── src/bin/sinte-voz.rs          # NUEVO
│   ├── src/singer/ cli.rs  run.rs  render.rs  phonemes.rs   # NUEVO
│   └── tests/singer_cli_e2e.rs       # NUEVO
└── sinte-mcp/src/
    ├── tools/voz.rs                  # NUEVO
    └── tools/mod.rs  workspace.rs    # + TOOLS, rutas voz/ y voz/scores/
assets/icons/sinte-voz-*.png  assets/sinte-voz.ico                    # NUEVO
packaging/linux/sinte-voz.desktop                                      # NUEVO
Makefile                              # + voz-run, voz-render, voz-smoke
.github/workflows/ci.yml              # + smoke de GUI de sinte-voz
README.md                             # + sección Sinte Voz
specs/020-mcp-server/contracts/mcp-tools.md   # + las tres herramientas
```

**Structure Decision**: módulos nuevos dentro de los crates existentes (R1), como en las specs 009 y
014. El DSP y el texto quedan dentro del gate de cobertura de `sinte-core` sin tocar el `Makefile`.

## Riesgos y orden recomendado

1. **Texto primero** (Historia 2): `lyric`, `syllable`, `g2p` y la tabla de ≥ 200 palabras. No
   depende de nada más y fija los tipos que usa todo el resto.
2. **Motor offline** (Historias 1 y 3, el MVP): fuente glotal → cascada de formantes → vocales
   sostenidas que pasan SC-2202 → consonantes → articulador y tiempos → `Singer` y su contrato →
   partitura y `sinte-voz render` sobre el render del estudio.
3. **Riesgo principal: la inteligibilidad de las consonantes** (SC-2204). Los objetivos de la tabla
   de fonemas son valores iniciales. La prueba de escucha va **antes** del panel, al final del paso 2,
   para tener tiempo de ajustar la tabla. Si no se llega al 70 % de palabras, el plan B es subir las
   duraciones de las consonantes y la amplitud de las explosiones antes de tocar la arquitectura.
4. Después: Studio (Historia 5), panel y canto en vivo (Historia 4) y MCP (Historia 6).
5. **Riesgo de la agenda en el Studio**: el cursor de agenda por pista convive con el cursor de
   reproducción existente. Los tests de `studio/engine/tests.rs` (loop, saltos, cambios de tempo)
   se extienden a pistas VOZ antes de tocar el motor.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| — (ninguna) | — | — |
