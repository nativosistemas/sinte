---
description: "Lista de tareas de la spec 022: voz cantada «Sinte Voz»"
---

# Tasks: Voz cantada «Sinte Voz» (022)

**Input**: documentos de diseño en `specs/022-sinte-voz/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: obligatorios. El Principio IV exige TDD: el test se escribe primero, se ve fallar, se
implementa y se refactoriza. Las tareas de test van antes que las de implementación de su historia.

**Organization**: una fase por historia de la spec, en orden de prioridad. Las seis historias entran en
el mismo PR (clarificación de 2026-12-17). La prueba de escucha (SC-2204) va al final de la Historia 3,
antes del panel, para tener tiempo de ajustar la tabla de fonemas (plan, «Riesgos»).

**Regla para cada tarea**: termina con `make fmt lint test` en verde y con las pruebas existentes de
Sinte, Drums, Sampler y Studio **sin modificar**, salvo las del Studio que la Fase 7 amplía. Las
decisiones de bajo nivel están en
[plan.md](plan.md#decisiones-de-bajo-nivel-fijadas-no-negociables-para-los-agentes): no se improvisan.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: se puede hacer en paralelo (archivos distintos, sin dependencias pendientes)
- **[USn]**: historia de la spec (Historia n)

---

## Phase 1: Setup

- [x] T001 [P] Añadir a `crates/sinte-core/src/constants.rs` las constantes de [data-model.md](data-model.md#constantes-nuevas-sinte-coresrcconstantsrs), con `///` y unidad en el nombre: `MAX_LYRIC_CHARS = 4096`, `MAX_SYLLABLES = 2048`, `MAX_PHONES_PER_SYLLABLE = 8`, `MAX_SCORE_NOTES = 2048`, `SINGER_CONTROL_FRAMES = 32`, `SINGER_SCHEDULE_CAPACITY = 16`, `SINGER_LOOKAHEAD_MS = 500.0`, `MAX_ONSET_LEAD_MS = 250.0`, `LIVE_ONSET_MAX_MS = 40.0`, `MIN_VOWEL_MS = 30.0`, `GLIDE_MS = 40.0`, `TRANSITION_VV_MS = 60.0`, `TRANSITION_CV_MS = 40.0`, `TRANSITION_VC_MS = 30.0`, `TRILL_TAPS = 3`, `FORMANT_COUNT = 5`, `VOICE_MIN_HZ = 50.0`, `VOICE_MAX_HZ = 1600.0`, `GLOTTAL_OQ_TENSE = 0.40`, `GLOTTAL_OQ_LAX = 0.80`, `GLOTTAL_JITTER_RATIO = 0.004`, `GLOTTAL_SHIMMER_DB = 0.3`, `VIBRATO_FADE_MS = 200.0`, `SINGER_VELOCITY_RANGE_DB = 24.0`, `VEL_TENSION_BOOST = 0.2`, `SINGER_LYRIC_QUEUE_CAPACITY = 2`.
- [x] T002 [P] Crear los esqueletos documentados: `crates/sinte-core/src/singer/mod.rs` (submódulos `lyric`, `syllable`, `g2p`, `phones`, `timing`, `articulator`, `backend`, `glottal`, `formant`, `params`, `shared`, `link`, `engine`) declarado en `crates/sinte-core/src/lib.rs`; `crates/sinte-preset/src/singer/mod.rs` (`format`, `factory`, `score`) declarado en `crates/sinte-preset/src/lib.rs`; `[[bin]] name = "sinte-voz"` en `crates/sinte-app/Cargo.toml` con `crates/sinte-app/src/bin/sinte-voz.rs` y `crates/sinte-app/src/singer/{mod,cli,run,render,phonemes}.rs` (de momento solo la ayuda de `clap`).

---

## Phase 2: Foundational (bloquea todas las historias)

**Purpose**: tipos de dominio del texto y de los fonemas, que usan todas las historias.

### Tests

- [x] T003 [P] Tests de `Lyric::parse` en `crates/sinte-core/src/singer/lyric.rs`: rechaza texto vacío (`LyricError::Empty`), más de 4096 caracteres (`TooLong`) y caracteres de control salvo `\n`; guarda el texto tal cual.
- [x] T004 [P] Tests de `Phone` en `crates/sinte-core/src/singer/phones.rs`: 31 variantes con índice estable; `class()` y `ipa(dialect)` según la tabla de [data-model.md](data-model.md#fonemas); `Yeismo` da `ʝ` con NEUTRO y `ʒ` con RIOPLATENSE; cada vocal tiene F1–F3 de research R5 y F4 3300, F5 3750, B 60/90/150/200/200.
- [x] T005 [P] Tests de `Syllable` en `crates/sinte-core/src/singer/syllable.rs`: es `Copy`; «`len` `1..=8`»; el núcleo contiene exactamente una vocal; el texto se recorta a 16 bytes en un límite de carácter; una sílaba de 9 fonemas da `SyllableTooLong`.

### Implementación

- [x] T006 [P] Implementar `Lyric`, `LyricError` y `LyricWarning` con sus mensajes en español en `crates/sinte-core/src/singer/lyric.rs` (T003 en verde).
- [x] T007 [P] Implementar `Phone`, `PhoneClass`, `Dialect` (`Neutro`, `Rioplatense`; defecto `Rioplatense`) y la tabla `const` de objetivos por fonema (formantes, anchos de banda, duración nominal, sonoridad, fricación) en `crates/sinte-core/src/singer/phones.rs` (T004 en verde).
- [x] T008 [P] Implementar `Syllable` y `SungSyllable` (`Syllable` o `Melisma`) en `crates/sinte-core/src/singer/syllable.rs` (T005 en verde).

**Checkpoint**: los tipos del texto y de los fonemas existen y están probados.

---

## Phase 3: Historia 2 — La letra se escribe como texto normal (P1)

**Goal**: la letra se separa en sílabas y fonemas por reglas. Va antes que la Historia 1 porque el
render la necesita.

**Independent Test**: `cargo test -p sinte-core --test singer_syllables --test singer_g2p` con la
tabla de ≥ 200 palabras al 100 % (SC-2203).

### Tests

- [x] T009 [P] [US2] Crear `crates/sinte-core/tests/fixtures/silabeo.tsv` con ≥ 200 palabras (`palabra<TAB>sí·la·bas<TAB>fonemas NEUTRO<TAB>fonemas RIOPLATENSE`), que cubra todos los casos de [lyric-syntax.md](contracts/lyric-syntax.md): diptongos, triptongos, hiatos con tilde, *h* intervocálica, *y* final, grupos inseparables, *tl*, tres y cuatro consonantes, dígrafos, *güe/güi*, *x* y su lista de excepciones, *r* múltiple tras *l n s*, alófonos [β ð ɣ] y [ŋ].
- [x] T010 [P] [US2] `crates/sinte-core/tests/singer_syllables.rs`: recorre `silabeo.tsv` y compara `syllabify`; casos de signos de [lyric-syntax.md](contracts/lyric-syntax.md#signos): `-` suelto = melisma, `-` pegado y `/` = corte manual, `_` = sinalefa, puntuación ignorada sin aviso, carácter desconocido descartado con `IgnoredChar { ch, position }`, `BadJoin`, `BadCut`, y más de 2048 sílabas = `TooManySyllables`.
- [x] T011 [P] [US2] `crates/sinte-core/tests/singer_g2p.rs`: recorre `silabeo.tsv` y compara los fonemas de las dos columnas de dialecto; contexto de frase (la puntuación y el salto de línea reinician la oclusiva sonora); tabla de [lyric-syntax.md](contracts/lyric-syntax.md#g2p).
- [x] T012 [P] [US2] Proptest en `crates/sinte-core/tests/singer_properties.rs`: para cualquier `String` de hasta 5000 caracteres, `Lyric::parse` + `analyze` nunca entra en pánico, nunca devuelve más de `MAX_SYLLABLES` sílabas ni una sílaba de más de 8 fonemas.

### Implementación

- [x] T013 [US2] Implementar la normalización (minúsculas; vocal + U+0301, u + U+0308 y n + U+0303 a su letra compuesta) y la tokenización (palabras, `-`, `_`, `/`, puntuación, contexto de frase) en `crates/sinte-core/src/singer/lyric.rs`.
- [x] T014 [US2] Implementar `syllabify` con las reglas 1–5 de [lyric-syntax.md](contracts/lyric-syntax.md#silabeo) en `crates/sinte-core/src/singer/syllable.rs` (T010 en verde).
- [x] T015 [US2] Implementar el G2P de la tabla de [data-model.md](data-model.md#fonemas) en `crates/sinte-core/src/singer/g2p.rs`, con la lista cerrada de excepciones de la *x* y `Phone::Yeismo` para *ll*/*y* consonántica (T011 en verde).
- [x] T016 [US2] Implementar `analyze(&Lyric) -> Result<LyricAnalysis, LyricError>` y `to_phones` en `crates/sinte-core/src/singer/mod.rs`, uniendo T013–T015 (T012 en verde).

**Checkpoint**: la letra se analiza; la tabla pasa al 100 %.

---

## Phase 4: Historia 1 — Cantar una partitura con letra desde la línea de comandos (P1) 🎯 MVP

**Goal**: `sinte-voz render partitura.json salida.wav` produce una voz afinada, con la vocal en el
tiempo de la nota, y determinista.

**Independent Test**: `cargo test -p sinte-core --test singer_pitch --test singer_formants --test
singer_render` y `cargo test -p sinte-app --test singer_cli_e2e`.

### Tests

- [x] T017 [P] [US1] Tests de la fuente en `crates/sinte-core/src/singer/glottal.rs`: periodo correcto a 110, 440 y 1000 Hz (±5 cents) a 44,1 y 48 kHz; salida 0 en la fase cerrada; OQ de 0,40 a 0,80 con TENSION; con la misma semilla, la misma salida; la `f0` se satura a [50, 1600] Hz.
- [x] T018 [P] [US1] `crates/sinte-core/tests/singer_formants.rs`: cada vocal sostenida 1 s con FORMANT 0 y sin vibrato; F1 y F2 medidos con LPC (orden 12, en el propio test, sin dependencias nuevas) dentro del ±10 % de research R5 (SC-2202).
- [x] T019 [P] [US1] Tests de `timing` en `crates/sinte-core/src/singer/timing.rs`: la vocal empieza en el frame de la nota; el ataque va antes y suma ≤ `MAX_ONSET_LEAD_MS`; si no cabe (silencio corto o nota anterior), se comprime en proporción dejando `MIN_VOWEL_MS` a la nota anterior; la coda termina en el final de la nota; nota más corta que sus consonantes ⇒ solo la vocal; melisma sin articulación.
- [x] T020 [P] [US1] `crates/sinte-core/tests/singer_pitch.rs`: partitura «la» en la nota 69 ⇒ parte vocal a 440 Hz ±5 cents (SC-2201) y /l/ antes de la vocal; «ca-sa» en dos notas ⇒ cada /a/ empieza en su nota (±1 bloque de control).
- [x] T021 [P] [US1] *(el repo no tiene contador de reservas: «sin reservas» se cumple por construcción —arrays fijos y `Copy`— y por revisión, como en los otros instrumentos)* Ampliar `crates/sinte-core/tests/instrument_contract.rs` con `Singer`: sin reservas en `render`, `schedule` y `handle_event` (contador de reservas), salida finita en `[-1, 1]`, render en bloques de 1, 32, 128, 1000 y 4096 frames igual al de una vez.
- [x] T022 [P] [US1] `crates/sinte-core/tests/singer_render.rs`: dos renders iguales bit a bit (SC-2205); palabra con más sílabas que notas ⇒ no falla y avisa `UnsungSyllables`; notas solapadas ⇒ la última corta a la anterior.
- [x] T023 [P] [US1] Proptest en `crates/sinte-core/tests/singer_properties.rs`: cualquier combinación válida de parámetros, letras y notas da salida finita en `[-1, 1]` (SC-2206).
- [x] T024 [P] [US1] Tests de `Score` en `crates/sinte-preset/tests/singer_score.rs`: lectura y escritura de `sinte-voz-score` v1 ([file-formats.md](contracts/file-formats.md#partitura-sinte-voz-score-v1)); «`notes` 1–2048»; tempo «40–300»; ≤ 64 KiB; valores no finitos ⇒ error; fuera de rango ⇒ saturado con aviso; `dialect` reemplaza el del sonido.
- [x] T025 [P] [US1] `crates/sinte-app/tests/singer_cli_e2e.rs`: `render` escribe un WAV con código 0, no sobrescribe sin `--force` (código 2), letra inválida ⇒ código 1 con el mensaje de `LyricError`, misma partitura ⇒ mismos bytes; `phonemes "yo"` imprime `ʒ o` y con `--dialect neutro`, `ʝ o`.

### Implementación

- [x] T026 [P] [US1] Implementar la fuente KLGLOTT88 en `crates/sinte-core/src/singer/glottal.rs`: fase Q0.32 con un incremento nuevo en `crates/sinte-core/src/phase.rs` (único cast), OQ por TENSION, TL de un polo, `poly_blep` en el cierre, aire = `Noise` × fase abierta, jitter y shimmer por periodo (T017 en verde).
- [x] T027 [P] [US1] Implementar el trait `VoiceBackend` en `crates/sinte-core/src/singer/backend.rs` y `VoiceFrame` (campos y rangos de [data-model.md](data-model.md#voiceframe-de-la-articulación-al-motor-cada-singer_control_frames--32-frames)).
- [x] T028 [US1] Implementar `FormantBackend` en `crates/sinte-core/src/singer/formant.rs`: 5 `Svf` en cascada (LP, `q = F/BW`), rama de fricación (2 `Svf` BP + paso alto), interpolación de objetivos entre `from` y `to` con `blend`, `Smoother` por muestra, `formant_scale` (T018 en verde).
- [x] T029 [US1] Implementar `timing` en `crates/sinte-core/src/singer/timing.rs` (T019 en verde).
- [x] T030 [US1] Implementar `SingerParamId` (23 parámetros, tabla de [data-model.md](data-model.md#parámetros-singerparamid-23-índice-estable-los-nuevos-van-al-final)) con `ParamTable` y `SingerParams` en `crates/sinte-core/src/singer/params.rs`, reutilizando `ParamId` en las filas «= Sinte»; `SingerShared` con `current_syllable: AtomicU32` en `crates/sinte-core/src/singer/shared.rs`.
- [x] T031 [US1] Implementar el `Articulator` en `crates/sinte-core/src/singer/articulator.rs`: estados `Idle → Onset → Nucleus → Coda → Release`, legato, agenda (array fijo de 16 ordenado por `due_in`; llena ⇒ descarta la más lejana y suma `dropped_events`), realización del yeísmo según DIALECT, ADSR y velocidad.
- [x] T032 [US1] Implementar `Singer<B: VoiceBackend = FormantBackend>: Instrument` con `schedule`, `clear_schedule` e `is_ringing`, y la salida PAN → VOLUME → `Effects` → `soft_knee` en `crates/sinte-core/src/singer/engine.rs` (T020–T023 en verde).
- [x] T033 [US1] Implementar `assign` (reparto de la letra sobre notas, data-model «Cambios en el Studio») en `crates/sinte-core/src/singer/mod.rs`.
- [x] T034 [US1] Implementar `TrackKind::Singer` (código 4, clave `"voz"`), la ranura con `Singer` y la agenda del Studio (ventana `SINGER_LOOKAHEAD_MS`, cursor por pista, `clear_schedule` al saltar, hacer loop o parar) en `crates/sinte-core/src/studio/{shared,engine}.rs`; `Clip.lyric` con `with_lyric` en `crates/sinte-core/src/studio/arrangement.rs`; `Song.lyrics` y `syllable_at` en `crates/sinte-core/src/studio/song.rs`; `AutoTarget::Singer` (`voz:<clave>`) en `crates/sinte-core/src/studio/automation.rs`.
- [x] T035 [US1] Implementar `SingerPreset` y `SingerFormat: PresetFormat` (`sinte-voz-preset` v1, subcarpeta `voz/`) en `crates/sinte-preset/src/singer/format.rs`, los presets de fábrica Init, Tenor, Soprano y Susurro (data-model) en `crates/sinte-preset/src/singer/factory.rs`, y `Sound::Singer` y `"lyric"` en el clip en `crates/sinte-preset/src/studio/format.rs` (letra solo en pistas `voz`).
- [x] T036 [US1] Implementar `Score` y su conversión a un proyecto de una pista VOZ en `crates/sinte-preset/src/singer/score.rs` (T024 en verde).
- [x] T037 [US1] Implementar `sinte-voz render` y `sinte-voz phonemes` ([cli.md](contracts/cli.md)) con `sinte_preset::studio::render` en `crates/sinte-app/src/singer/{cli,render,phonemes}.rs` (T025 en verde).

**Checkpoint**: MVP: el CLI canta una partitura.

---

## Phase 5: Historia 3 — Elegir la voz y darle expresión (P1)

**Goal**: vibrato, portamento, FORMANT, BREATH, TENSION y velocidad funcionan como dice la spec.

**Independent Test**: `cargo test -p sinte-core --test singer_expression`.

- [x] T038 [P] [US3] `crates/sinte-core/tests/singer_expression.rs`: VIBRATO 50 cents ⇒ oscilación de ±50 cents a VIB RATE que empieza tras VIB DELAY y crece en `VIBRATO_FADE_MS`; PORTAMENTO 100 ms ⇒ la altura pasa de una nota a otra en 100 ms ±10 %; FORMANT +0,2 ⇒ F1 y F2 ×1,2 ±5 % y la misma `f0`; BREATH alto ⇒ más energía de ruido y la vocal sigue midiendo dentro del ±15 %; velocidad 110 frente a 40 ⇒ más nivel y más energía por encima de 2 kHz.
- [x] T039 [US3] Implementar vibrato, portamento (en cents, curva exponencial), ganancia y brillo por velocidad en `crates/sinte-core/src/singer/articulator.rs` (T038 en verde).
- [x] T040 [US3] Crear `specs/022-sinte-voz/escucha/vocales.json` (las 5 vocales en orden aleatorio fijo) y `specs/022-sinte-voz/escucha/palabras.json` (30 palabras, una nota cada una) y `specs/022-sinte-voz/escucha/resultados.md` con la plantilla de la prueba (quickstart, paso 8).
- [x] T041 [US3] *(hecha: 3 rondas y 4 comparaciones; vocales 5/5, palabras 13/30 — SC-2204 no se cumple con formantes, pasa a la spec 023; ver `escucha/resultados.md`)* Renderizar los WAV de la prueba de escucha y dejarlos para el autor del proyecto (SC-2204: una persona). Ajustar la tabla de fonemas de `crates/sinte-core/src/singer/phones.rs` según su resultado (plan, «Riesgos», punto 3).

**Checkpoint**: las tres historias P1 funcionan desde el CLI.

---

## Phase 6: Historia 4 — Escribir y tocar en el programa (P2)

**Goal**: el panel de Sinte Voz con la letra, el canto en vivo y los presets.

**Independent Test**: «do-re-mi» cargada ⇒ tres pulsaciones cantan do, re, mi; la cuarta, do; RESET
vuelve al principio (test de motor + smoke de GUI).

- [x] T042 [P] [US4] Tests de `LyricLink` en `crates/sinte-core/src/singer/link.rs`: una hoja nueva llega por la cola y la vieja vuelve por la de retiro; el cursor vuelve a 0 con `Reset` y con una hoja nueva; con la cola llena `send` devuelve la hoja; sin reservas en el lado del audio.
- [x] T043 [P] [US4] Test en `crates/sinte-core/tests/singer_render.rs`: con la hoja «do-re-mi», cuatro Note On en vivo cantan do, re, mi, do; legato pasa a la sílaba nueva sin cortar; sin letra canta VOWEL; el ataque en vivo dura ≤ `LIVE_ONSET_MAX_MS`.
- [x] T044 [US4] Implementar `LyricLink`, `LyricSender` y `LyricSheet` en `crates/sinte-core/src/singer/link.rs` y el modo en vivo de `Singer::handle_event` (T042 y T043 en verde).
- [x] T045 [US4] Implementar el widget `LyricField` (edición y canto, tokens de `theme.rs`, en `hit_rects()`) en `crates/sinte-gui/src/widgets/lyric.rs`, con su test de contraste.
- [x] T046 [US4] Implementar `SingerApp` en `crates/sinte-gui/src/singer/` con los módulos LETRA, FUENTE, TRACTO, EXPRESIÓN, AMP, EFECTOS y SALIDA; layout en `crates/sinte-gui/src/layout/singer.rs` (lienzo 1120 × 720); `PresetBar<SingerFormat>`; ampliar el test de un control por parámetro, sin solapes y ≥ 24 × 24 a `SingerApp`.
- [x] T047 [US4] Implementar `sinte-voz play` (`--preset`, `--lyric`, audio, MIDI, `--screenshot`) y `sinte-voz presets` en `crates/sinte-app/src/singer/{cli,run}.rs`; `make voz-run` y `make voz-smoke` en `Makefile`; smoke en `.github/workflows/ci.yml`.

**Checkpoint**: Sinte Voz se toca en vivo.

---

## Phase 7: Historia 5 — Pista VOZ en Sinte Studio (P2)

**Goal**: **+ VOZ**, letra por clip y exportación idéntica al render del CLI.

**Independent Test**: `cargo test -p sinte-preset --test singer_studio`.

- [x] T048 [P] [US5] Ampliar `crates/sinte-core/src/studio/engine/tests.rs` a pistas VOZ: la consonante empieza antes del tiempo de la nota; loop, salto y cambio de tempo durante la reproducción vacían la agenda y no dejan notas colgadas; el render en bloques es igual al de una vez.
- [x] T049 [P] [US5] `crates/sinte-preset/tests/singer_studio.rs`: proyecto con DRUMS + VOZ guardado y abierto con la letra; duplicar y mover un clip conserva su letra; deshacer y rehacer también; letra en un clip que no es VOZ ⇒ error del proyecto; la voz exportada es idéntica al render de la misma partitura con `sinte-voz render`.
- [x] T050 [US5] Completar lo que falte de T034 y T035 para que T048 y T049 pasen.
- [x] T051 [US5] Botón **+ VOZ**, EDIT con el panel de la voz y `LyricField` para la letra del clip seleccionado, y las sílabas visibles en el clip, en `crates/sinte-gui/src/studio/`.

**Checkpoint**: la voz convive con los demás instrumentos del Studio.

---

## Phase 8: Historia 6 — Cantar desde Claude (MCP) (P3)

**Independent Test**: `cargo test -p sinte-mcp --test protocol -- voz`.

- [x] T052 [P] [US6] Tests de protocolo de `voz_save_preset`, `voz_save_score` y `voz_render` en `crates/sinte-mcp/tests/protocol.rs`: escriben en `voz/` y `voz/scores/`, no sobrescriben sin `overwrite`, nunca salen de la carpeta, letra inválida ⇒ `isError` con el mensaje en español y nada escrito; `voz_save_score` devuelve `syllables`; `list_files` y `list_parameters` incluyen la voz.
- [x] T053 [US6] Implementar las tres herramientas en `crates/sinte-mcp/src/tools/voz.rs`, registrarlas en `TOOLS` (`crates/sinte-mcp/src/tools/mod.rs`) y las rutas en `crates/sinte-mcp/src/workspace.rs`; copiar el contrato a `specs/020-mcp-server/contracts/mcp-tools.md` (T052 en verde).

---

## Phase 9: Polish & Cross-Cutting

- [x] T054 [P] Benchmark `crates/sinte-core/benches/singer.rs` (SC-2207: bloque de 128 frames a 48 kHz en < 267 µs).
- [x] T055 [P] Eventos de log de [logging-events.md](contracts/logging-events.md) en `sinte-app`, `sinte-gui` y `sinte-mcp`.
- [x] T056 [P] Iconos `assets/icons/sinte-voz-*.png` y `assets/sinte-voz.ico`, `packaging/linux/sinte-voz.desktop`, y `sinte-voz` en los scripts de paquete del `Makefile` y de `scripts/`.
- [x] T057 [P] Sección «Sinte Voz» en `README.md` (tabla de programas, uso rápido, partitura, letra y límites).
- [x] T058 *(CI en verde: fmt, clippy, tests Linux y Windows, coverage, supply-chain, smoke de los paneles y web)* Recorrer `quickstart.md` de punta a punta, con `make fmt lint test cov deny audit` en verde.

---

## Dependencies & Execution Order

- Setup (F1) → Foundational (F2) → US2 (F3) → US1 (F4) → US3 (F5) → {US4 (F6), US5 (F7)} → US6 (F8) → Polish (F9).
- US1 necesita US2 (la letra) y la parte del Studio de T034–T035, porque el render del CLI pasa por el
  render del estudio (R10).
- US4 y US5 se pueden hacer en paralelo después de US3. US6 solo necesita US1.

### Parallel Opportunities

- F2: T003, T004 y T005 juntos; después T006, T007 y T008.
- F3: T009–T012 juntos.
- F4: T017–T025 juntos (tests); T026 y T027 juntos.
- F9: T054–T057 juntos.

## Implementation Strategy

1. **MVP** = F1–F4: el CLI canta una partitura con letra. Se valida con el paso 2 del quickstart.
2. F5 y la prueba de escucha (el riesgo principal) antes de construir interfaces.
3. Panel, Studio y MCP, cada uno probado por separado.
4. Un solo PR (#26), que pasa de borrador a listo al terminar F9.
