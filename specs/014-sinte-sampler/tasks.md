---
description: "Lista de tareas de la spec 014: sampler «Sinte Sampler»"
---

# Tasks: Sampler «Sinte Sampler» (014)

**Input**: documentos de diseño en `specs/014-sinte-sampler/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: obligatorios. El Principio IV de la constitución exige TDD: en cada tarea de implementación,
el test se escribe primero, se ve fallar, se implementa y se refactoriza. Las tareas de test van antes
que las de implementación de su historia.

**Organization**: una fase por historia de usuario de la spec, en orden de prioridad. La Historia 8
(presets, P2) va antes que la 7 (plugin, P2) porque el estado del plugin es el formato de preset. Las
rutas son relativas a la raíz del repositorio.

**Regla para cada tarea**: termina con `make fmt lint test` en verde y con las pruebas existentes de
Sinte, Sinte Drums y Sinte Studio **sin modificar** (SC-1411), salvo las del Studio que la Fase 11 amplía.
Las decisiones de bajo nivel están en
[plan.md](plan.md#decisiones-de-bajo-nivel-fijadas-no-negociables-para-los-agentes): no se improvisan.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: se puede hacer en paralelo (archivos distintos, sin dependencias pendientes)
- **[USn]**: historia de la spec (Historia n)

---

## Phase 1: Setup

**Purpose**: despejar el riesgo técnico abierto (research R8) y preparar el esqueleto.

- [x] T001 Spike de research R8 en una rama desechable: añadir `rfd = "0.18"` (features por defecto) a `[workspace.dependencies]` en `Cargo.toml` y a `crates/sinte-gui/Cargo.toml`; abrir `rfd::FileDialog::new().add_filter("WAV", &["wav", "WAV"]).pick_file()` desde un botón de prueba (a) en la app suelta y (b) en el editor del plugin dentro de un anfitrión (en macOS, en el hilo principal). Pasar `cargo deny check` y `cargo audit --deny warnings` con el árbol nuevo (si `deny.toml` exige excepciones de duplicados, justificarlas). Anotar el resultado en `specs/014-sinte-sampler/research.md` (R8, «Verificación»), indicando qué sistemas se probaron a mano y cuáles quedan pendientes. Si falla, aplicar el plan B de R8 (sin `rfd`; campo de ruta en el plugin) y actualizar FR-1417 y FR-1454 de `spec.md` y `plan.md` antes de seguir con las Fases 3 y 10.
- [x] T002 [P] Añadir a `crates/sinte-core/src/constants.rs` las constantes de [contracts/core-api.md](contracts/core-api.md#constantes-nuevas-constantsrs), con documentación `///` y la unidad en el nombre: `MAX_SAMPLE_FILE_BYTES = 64 × 1024 × 1024`, `MAX_SAMPLE_SECONDS = 60`, `MIN_SAMPLE_RATE_HZ = 8_000`, `MAX_SAMPLE_RATE_HZ = 192_000`, `MAX_SAMPLE_FRAMES = MAX_SAMPLE_SECONDS × MAX_SAMPLE_RATE_HZ`, `MAX_SAMPLE_PATH_BYTES = 4096`, `MIN_PLAYBACK_RATIO = 2⁻¹⁰`, `MAX_PLAYBACK_RATIO = 2⁶`, `MIN_REGION_FRAMES = 64`, `SAMPLER_DECLICK_MS = 3.0`, `SAMPLER_VELOCITY_RANGE_DB = 36.0`, `SAMPLE_SWAP_QUEUE = 4`, `SAMPLE_RETIRE_QUEUE = 4`, `SAMPLE_RETIRE_POLL_MS = 100`, `SAMPLE_OVERVIEW_POINTS = 512`.
- [x] T003 [P] Crear los esqueletos vacíos y documentados: `crates/sinte-core/src/sampler/mod.rs` (submódulos `params`, `shared`, `buffer`, `swap`, `region`, `voice`, `engine`) declarado en `crates/sinte-core/src/lib.rs`; `crates/sinte-preset/src/sampler/mod.rs` (submódulos `wav`, `loader`, `overview`, `format`, `factory`) declarado en `crates/sinte-preset/src/lib.rs`, con `hound.workspace = true` en `crates/sinte-preset/Cargo.toml`; y `[[bin]] name = "sinte-sampler"` en `crates/sinte-app/Cargo.toml` con `crates/sinte-app/src/bin/sinte-sampler.rs` y `crates/sinte-app/src/sampler/{mod,cli,run,render}.rs` (de momento solo imprime la ayuda de `clap`).

---

## Phase 2: Foundational (bloquea todas las historias)

**Purpose**: el refactor de asignación de voces (research R11), la posición Q32.32 (R5) y los tipos de
dominio del sampler.

**⚠️ CRITICAL**: ninguna historia empieza hasta terminar esta fase; las pruebas de Sinte siguen en verde sin tocarlas.

### Tests

- [x] T004 [P] Test de caracterización en `crates/sinte-core/src/voice_alloc.rs` **antes** del refactor: una batería de secuencias de Note On/Off sobre 8 voces (misma nota sonando, voces libres, todas sostenidas, mezcla de liberadas) y, para cada una, la voz que elige hoy `Engine::voice_for` en `crates/sinte-core/src/engine.rs`. La misma batería debe dar el mismo índice con `voice_alloc::pick`.
- [x] T005 [P] Tests unitarios de `SamplePos`, `sample_increment` y `fraction_to_frame` en `crates/sinte-core/src/phase.rs`: `sample_increment(1.0) == 1 << 32` y `sample_increment(2.0) == 2 << 32`; `ratio` por debajo de `MIN_PLAYBACK_RATIO` o por encima de `MAX_PLAYBACK_RATIO` satura; NaN e ±inf ⇒ 0; `SamplePos::advanced` satura en `u64::MAX`; `frame()` y `fraction()` (en `[0, 1)`) de ida y vuelta para varias posiciones; `fraction_to_frame`: «`fraction` saturada a `[0, 1]`; `round(fraction × frames)`; no finito ⇒ 0».
- [x] T006 [P] Tests unitarios de `SamplerParamId` en `crates/sinte-core/src/sampler/params.rs`: 32 ids, `index()` igual a la posición en `ALL` (orden de las tablas # 0–31 de [data-model.md](data-model.md#parámetros-samplerparamid-32-en-total--64-por-la-máscara-de-edición)), claves únicas con ida y vuelta por `from_key`, y cada `spec()` con el rango, defecto, curva y unidad de la tabla. Las filas «= Sinte» se comparan con el `spec()` de la clave homónima de `ParamId`, salvo los defectos propios: `sustain` = 1, `release` = 150 ms, `cutoff` = `MAX_CUTOFF_HZ`, `volume` = 0,8.
- [x] T007 [P] Tests unitarios de `SampleBuffer::new` en `crates/sinte-core/src/sampler/buffer.rs`: acepta mono y estéreo; rechaza `data.len() != frames × canales`, 0 frames, más de `MAX_SAMPLE_FRAMES`, frecuencia fuera de `8 000..=192 000` y cualquier valor no finito; `frame(i)` devuelve el mismo valor en L y R para mono, y silencio para `i >= frames`.

### Implementación

- [x] T008 Crear `crates/sinte-core/src/voice_alloc.rs` con el trait `VoiceSlot` y `pick` ([core-api](contracts/core-api.md#refactor-compartido-voice_alloc)); implementar `VoiceSlot` para `Voice` y hacer que `Engine::poly_note_on` use `pick` en `crates/sinte-core/src/engine.rs`, borrando `voice_for` (T004 en verde; pruebas de Sinte sin cambios).
- [x] T009 [P] Implementar `SamplePos`, `sample_increment` y `fraction_to_frame` en `crates/sinte-core/src/phase.rs`, con los únicos `#[allow(clippy::cast_*)]` nuevos del sampler y su comentario de por qué el cast es seguro (T005 en verde).
- [x] T010 [P] Implementar `SamplerParamId` (32 variantes), sus `ParamSpec` reutilizando las constantes de Sinte, `impl ParamTable`, `choice_label` (`mode`: `ONE-SHOT`/`LOOP`; filtro y chorus como Sinte) y `SamplerParams` (`PlaybackParams`, `AmpParams`, `FilterParams`, `EffectsParams`, `volume`, `pan`) en `crates/sinte-core/src/sampler/params.rs` (T006 en verde).
- [x] T011 [P] Implementar `Channels`, `SampleBuffer` y `SampleError` (variantes de [data-model.md](data-model.md#sampleerror-lo-que-ve-el-usuario-nunca-incluye-la-ruta), con sus mensajes en español que llevan solo el nombre del archivo) en `crates/sinte-core/src/sampler/buffer.rs` (T007 en verde).
- [x] T012 Implementar `SamplerShared` en `crates/sinte-core/src/sampler/shared.rs`: `ParamStoreOf<SamplerParamId>`, `active_sample_id: AtomicU64` (0 = sin sample), `Arc<EngineMetrics>`, e `impl ParamSource<Snapshot = SamplerParams>` sin reservas, con un test de que `snapshot()` devuelve los valores escritos con `set`.

**Checkpoint**: Sinte compila y suena igual; los tipos del sampler existen y están probados.

---

## Phase 3: Historia 1 — Cargar un sample y tocarlo en el teclado (P1) 🎯 MVP

**Goal**: un WAV válido se carga fuera del hilo de audio y se toca transportado en todo el teclado, en la
app y offline.

**Independent Test**: con un WAV de La 440 y ROOT 69, la nota 81 suena a 880 Hz y dura la mitad en un
render offline; en la app, soltar el WAV en la ventana y tocar suena (Historia 1, escenarios 1–6).

### Tests

- [x] T013 [P] [US1] Test de integración `crates/sinte-core/tests/sampler_pitch.rs` (SC-1401): con un `SampleBuffer` de seno de 1 kHz generado en el test, ROOT 60 y salida a 48 kHz, la nota 60 da 1 kHz, la 72 da 2 kHz y la 48 da 500 Hz (error < 1 cent, medido por cruces por cero con interpolación); con el sample a 44,1 kHz y a 96 kHz la nota raíz sigue dando 1 kHz; TRANSPOSE +12 y FINE +100 suben 1 octava y 1 semitono; la duración de la nota 72 en ONE-SHOT es la mitad que la de la 60.
- [x] T014 [P] [US1] Tests unitarios del lector en `crates/sinte-core/src/sampler/voice.rs`: interpolación lineal exacta entre dos frames (`fraction` 0, 0,25 y 0,5); leer en el último frame no accede fuera del sample (`get()`) y el siguiente es silencio; la voz pasa a `Idle` al llegar a END en ONE-SHOT; Note Off lleva la envolvente a release sin chasquido (salto entre muestras < 0,01 con un seno de 0 dBFS).
- [x] T015 [P] [US1] Test de integración `crates/sinte-core/tests/sampler_swap.rs` (FR-1414, FR-1415): (a) sin sample, una nota da silencio exacto; (b) un `SampleSwap` empujado entre bloques se aplica en el bloque siguiente y `active_sample_id` lo refleja; (c) con notas sonando, el swap funde las voces antiguas en 3 ms (salto máximo entre muestras acotado) y la nota siguiente usa el sample nuevo; (d) el `Arc` del sample viejo llega por la cola de retiro y `Arc::strong_count` lo confirma como única referencia restante; (e) 10 swaps seguidos con la cola de retiro llena esperan sin perderse y gana el último; (e2) SC-1403: 100 sustituciones durante 100 bloques con notas sonando, sin silencios inesperados ni valores no finitos en la salida; (f) `Sampler::render` no reserva ni libera memoria durante todo el test (contador de reservas de las pruebas de la spec 008).
- [x] T016 [P] [US1] Tests de `read_wav` (casos válidos) en `crates/sinte-preset/src/sampler/wav.rs`: archivos generados con `hound` en el test — mono y estéreo × PCM 16/24/32 bits y float 32 × 8; 44,1; 48 y 192 kHz — se leen con los valores esperados (`n` bits ÷ `2^(n−1)`), con su `channels`, `sample_rate_hz` y `frames`.
- [x] T017 [P] [US1] Tests de `SampleLoader` en `crates/sinte-preset/src/sampler/loader.rs`: `load_now(Path)` deja el swap en la cola y devuelve un `SampleInfo` con `id` creciente y `display_name` sin ruta; `request` no bloquea y termina en `Ready`; el `Arc` que vuelve por la cola de retiro se suelta en el hilo `sample-loader` (comprobado con un `SampleBuffer` envuelto en un tipo de test que registra en qué hilo se hace `drop`); `current()` devuelve el último sample cargado.

### Implementación

- [x] T018 [US1] Implementar `read_wav` y `load_path` (solo formatos admitidos y la ruta feliz; el endurecimiento completo es la Fase 4) en `crates/sinte-preset/src/sampler/wav.rs`, siguiendo el orden de research R3 y leyendo el tamaño del descriptor abierto como `library::load_path` (T016 en verde).
- [x] T019 [P] [US1] Implementar `SampleOverview` (512 pares mín./máx. sobre la mezcla de canales) en `crates/sinte-preset/src/sampler/overview.rs`, con un test de que un seno de 0 dBFS da extremos ±1 y el silencio da 0.
- [x] T020 [US1] Implementar `SampleSwap`, `SampleLink` y la creación de las dos colas `rtrb` (`SAMPLE_SWAP_QUEUE`, `SAMPLE_RETIRE_QUEUE`) en `crates/sinte-core/src/sampler/swap.rs`.
- [x] T021 [US1] Implementar `Reader` y `SamplerVoice` en `crates/sinte-core/src/sampler/voice.rs`: lector principal (posición Q32.32, incremento de research R5, interpolación lineal con `get()`), `SampleSlot { Current, Previous }` sin `Arc`, envolvente de amplitud `AdsrEnvelope`, ONE-SHOT de START a END = 0 %–100 % (las regiones completas llegan en la Fase 5) con el fundido de 3 ms antes de END, e `impl VoiceSlot` (T014 en verde).
- [x] T022 [US1] Implementar `Sampler` en `crates/sinte-core/src/sampler/engine.rs`: `new` (devuelve `(Sampler, SampleLink)` y reserva todo), `set_sample_immediate`, las reglas por bloque del [data-model](data-model.md#sampler) (retiro y aceptación de swaps), asignación con `voice_alloc::pick`, `volume`/`pan` suavizados y `shaper::soft_knee` a la salida, e `impl Instrument` (T013 y T015 en verde).
- [x] T023 [US1] Añadir `Sampler` a `crates/sinte-core/tests/instrument_contract.rs` (salida finita en `[-1, 1]` e independiente del tamaño de bloque) con un sample de ruido cargado.
- [x] T024 [US1] Implementar `SampleLoader` en `crates/sinte-preset/src/sampler/loader.rs` ([sample-loading](contracts/sample-loading.md#api)): hilo `sample-loader`, `request`, `load_now`, `status`, `current`, vaciado de la cola de retiro cada `SAMPLE_RETIRE_POLL_MS`, y los eventos `sample_loaded`, `sample_rejected`, `sample_missing`, `sample_unloaded` y `sample_swap_pending` de [logging-events.md](contracts/logging-events.md) (T017 en verde).
- [x] T025 [P] [US1] Widget `WaveView` en `crates/sinte-gui/src/widgets/wave.rs` (justificado en el plan): dibuja un `SampleOverview` y cuatro marcas, solo con tokens de `theme.rs`; test de contraste de las marcas (≥ 3:1) en el test de contraste existente.
- [x] T026 [US1] Layout `crates/sinte-gui/src/layout/sampler.rs` (lienzo base 1120 × 720, módulos SAMPLE → PLAYBACK → AMP → FILTER → EFFECTS → OUTPUT de FR-1450, con todos los huecos de los 32 parámetros reservados) y `SamplerApp` en `crates/sinte-gui/src/sampler/app.rs` con el panel SAMPLE en `crates/sinte-gui/src/sampler/panels/sample.rs`: LOAD (`Button`, en `hit_rects()`), nombre, duración, canales, frecuencia, `WaveView`, aviso «Carga un sample» cuando no hay ninguno, teclado del ordenador y en pantalla como en Sinte.
- [x] T027 [US1] Carga desde la GUI en `crates/sinte-gui/src/sampler/load.rs`: LOAD abre `rfd::FileDialog` (filtro WAV) y pasa la ruta a `SampleLoader::request`; los archivos soltados en la ventana (`RawInput::dropped_files`, el último si hay varios) también; `sample_dialog_failed` si el diálogo no abre, con el error en el panel. Test de que soltar un archivo produce exactamente un `request` con su ruta.
- [x] T028 [US1] `sinte-sampler play` en `crates/sinte-app/src/sampler/{cli,run}.rs`: audio con `AudioProcessor<Sampler, SamplerShared>`, MIDI, `SampleLoader` conectado al `SampleLink`, opción `--sample <ARCHIVO.wav>` y `--screenshot` para el smoke ([cli.md](contracts/cli.md#sinte-sampler-play)).

**Checkpoint**: MVP — se carga un WAV y se toca, en la app y offline.

---

## Phase 4: Historia 2 — Archivos inválidos o peligrosos no rompen nada (P1)

**Goal**: cualquier archivo inválido se rechaza con un mensaje claro, sin cuelgues ni reservas grandes, y
el sample anterior sigue sonando.

**Independent Test**: el corpus de [sample-loading.md](contracts/sample-loading.md#corpus-de-pruebas-cratessinte-presettestsfixtureswav)
pasa entero y la app sigue sonando tras cada rechazo (Historia 2, SC-1402).

### Tests

- [x] T029 [P] [US2] Test `crates/sinte-preset/tests/wav_corpus.rs` con los archivos de `crates/sinte-preset/tests/fixtures/wav/` (versionados, < 4 KiB cada uno) y los de límite generados en `tempdir`: cada fila de la tabla del corpus da exactamente el resultado indicado (`Empty`, `TooLong`, `TooLarge`, `Truncated`, `Unsupported`, `NotWav`, `NonFinite`, `NotAFile`).
- [x] T030 [P] [US2] Test de reserva acotada en `crates/sinte-preset/tests/wav_corpus.rs`: con el contador de reservas de las pruebas, una cabecera que declara 2 GiB de datos en un archivo de 1 KiB se rechaza sin reservar más de 64 KiB, y un archivo de 64 MiB + 1 byte se rechaza sin leer sus datos. *(Hecho con un lector que cuenta bytes leídos: no hay contador de reservas sin `unsafe`; ver research R3.)*
- [x] T031 [P] [US2] Proptest en `crates/sinte-preset/tests/wav_corpus.rs`: 0–4 KiB de bytes aleatorios, con y sin una cabecera RIFF/WAVE válida delante, dan siempre `Ok` o `Err` y nunca panic.
- [x] T032 [P] [US2] Test en `crates/sinte-preset/src/sampler/loader.rs`: con un sample cargado, `request` de un archivo inválido deja `status() = Failed { name, reason }`, `current()` y `active_sample_id` sin cambios, y una carga válida posterior vuelve a `Ready`.

### Implementación

- [x] T033 [US2] Completar el endurecimiento de `read_wav` y `load_path` en `crates/sinte-preset/src/sampler/wav.rs` (research R3, pasos 1–5): límite de 64 MiB por el descriptor abierto, `Read` acotado con `take`, rechazo de formato/canales/frecuencia no admitidos antes de leer datos, duración declarada de «1 frame – 60 s», datos declarados que no caben en el archivo ⇒ `Truncated` antes de reservar, y rechazo de valores no finitos (T029–T031 en verde).
- [x] T034 [US2] Mostrar `Failed` y `Missing` en el panel SAMPLE (`crates/sinte-gui/src/sampler/panels/sample.rs`) con el mensaje de `SampleError`, sin ventanas modales, y quitarlo al cargar un sample válido (FR-1453) (T032 en verde).

**Checkpoint**: Historias 1 y 2 funcionan.

---

## Phase 5: Historia 3 — Dar forma al sonido (P1)

**Goal**: START/END, envolvente, filtro, efectos y salida, con los mismos controles que Sinte.

**Independent Test**: con ruido blanco, bajar CUTOFF reduce la energía por encima del corte; con START al
25 % la nota empieza en ese punto (Historia 3, escenarios 1–5).

### Tests

- [x] T035 [P] [US3] Tests unitarios de `SampleRegion::new` en `crates/sinte-core/src/sampler/region.rs`, uno por regla del [data-model](data-model.md#sampleregion-frames-del-sample-calculada-por-nota-y-en-cada-vuelta-de-loop): invariantes «`0 ≤ start < end ≤ frames`, `end − start ≥ min(64, frames)`», «`start ≤ loop_start < loop_end ≤ end`» y «`xfade ≤ (loop_end − loop_start) / 2` y `≤ loop_start − start`»; START ≥ END se corrige; un sample de menos de 64 frames usa todo el sample. Proptest: para cualquier combinación de fracciones (incluidas NaN e ±inf) y `frames` en `1..=MAX_SAMPLE_FRAMES`, las invariantes se cumplen.
- [x] T036 [P] [US3] Tests de integración en `crates/sinte-core/tests/sampler_pitch.rs` (o un archivo nuevo `sampler_shape.rs`): START 25 % empieza en el frame `round(0,25 × frames)`; END 50 % en ONE-SHOT termina ahí con fundido aunque la nota siga pulsada; con ruido blanco y filtro paso bajo a 500 Hz, la energía por encima de 2 kHz cae al menos 20 dB; con los mismos parámetros de filtro y efectos, `StereoFilter` y `Effects` dan la misma salida que en Sinte para la misma entrada.
- [x] T037 [P] [US3] Test en `crates/sinte-core/tests/sampler_shape.rs`: mover CUTOFF, VOLUME y PAN de un extremo a otro en un frame mientras suena no produce saltos entre muestras mayores que con el parámetro quieto (FR-1430).

### Implementación

- [x] T038 [US3] Implementar `SampleRegion` en `crates/sinte-core/src/sampler/region.rs` y usarla en `Reader` al empezar cada nota (T035 en verde).
- [x] T039 [US3] Añadir a `SamplerVoice` la envolvente de filtro y `StereoFilter`, y al `Sampler` el bloque `Effects` y la aplicación suavizada de `set_params`, en `crates/sinte-core/src/sampler/{voice,engine}.rs` (T036 y T037 en verde).
- [x] T040 [P] [US3] Paneles PLAYBACK (ROOT, TRANSPOSE, FINE, START, END; MODE y los controles de loop quedan para la Fase 6), AMP, FILTER, EFFECTS y OUTPUT en `crates/sinte-gui/src/sampler/panels/{playback,amp,filter,effects,output}.rs`, reutilizando los widgets genéricos sobre `ParamTable` y los paneles de Sinte donde se pueda; las marcas de START y END en `WaveView`.
- [x] T041 [US3] Extender a `SamplerApp` el test de interfaz (cada parámetro tiene exactamente un control, ninguno se solapa, zona interactiva ≥ 24 × 24, LOAD en `hit_rects()`) en el mismo archivo de test que usan Sinte y Drums dentro de `crates/sinte-gui/src/`. *(Hecho en `sampler/app.rs`, con la misma forma que el de Sinte en `panels/mod.rs`; Drums tiene el suyo en su módulo. MODE y los controles del loop figuran como pendientes de la Historia 4.)*

**Checkpoint**: Historias 1–3 funcionan.

---

## Phase 6: Historia 4 — Notas sostenidas con loop (P1)

**Goal**: MODE LOOP con LOOP START/END y crossfade sin chasquidos.

**Independent Test**: con un sample de 1 s y loop 40 %–60 %, una nota de 5 s suena todo el tiempo sin
saltos en cada vuelta (Historia 4, SC-1405).

### Tests

- [x] T042 [P] [US4] Test de integración `crates/sinte-core/tests/sampler_loop.rs`: (a) con MODE LOOP y una nota de 5 s, la salida no llega a silencio antes del Note Off; (b) cada vuelta salta a LOOP START conservando la fracción (posición comprobada con un sample rampa); (c) SC-1405: en 10 s de nota con CROSSFADE > 0 sobre un sample de ruido filtrado, el salto máximo entre muestras de la salida no supera el salto máximo dentro del propio sample; (d) tras el Note Off el loop sigue durante el release y después la voz queda `Idle`; (e) mover LOOP START y LOOP END mientras suena no produce saltos mayores que en (c); (f) con LOOP START = START, el crossfade efectivo es 0 y no hay lecturas fuera del sample.

### Implementación

- [x] T043 [US4] Implementar el loop y el crossfade de research R6 en `crates/sinte-core/src/sampler/voice.rs`: salto `pos −= loop_len`, mezcla `(1 − t)·s(pos) + t·s(pos − loop_len)` en los últimos `xfade` frames y recálculo de `SampleRegion` en cada vuelta (T042 en verde).
- [x] T044 [US4] Completar el panel PLAYBACK con MODE (`Segmented`), LOOP START, LOOP END y CROSSFADE en `crates/sinte-gui/src/sampler/panels/playback.rs`, mostrando el crossfade **efectivo** en su valor; marcas de LOOP START/END y tramo sombreado en `WaveView`; el test de interfaz de T041 sigue en verde.

**Checkpoint**: Historias 1–4 funcionan.

---

## Phase 7: Historia 5 — Tocar acordes y con dinámica (P1)

**Goal**: 8 voces con robo sin chasquidos, re-disparo desde START y velocidad.

**Independent Test**: 12 notas a la vez suenan las más recientes sin chasquidos; la misma nota con
velocidades 1, 64 y 127 da picos crecientes (Historia 5, escenarios 1–6).

### Tests

- [x] T045 [P] [US5] Tests en `crates/sinte-core/src/sampler/engine.rs`: 8 notas suenan todas; la 9.ª roba la más antigua según `voice_alloc::pick`; el robo y el re-disparo de la misma nota funden el lector viejo en 3 ms con el lector de cola (salto máximo entre muestras acotado) y el nuevo empieza en START sin retraso.
- [x] T046 [P] [US5] Tests de velocidad en `crates/sinte-core/src/sampler/engine.rs` (research R12): con VELOCITY = 1 la ganancia es `10^((v/127 − 1) · 36 / 20)` y crece estrictamente con `v`; con VELOCITY = 0 es 1 para cualquier `v`; la velocidad 0 se trata como Note Off.
- [x] T047 [P] [US5] Proptest `crates/sinte-core/tests/sampler_properties.rs` (SC-1406): para cualquier combinación válida de los 32 parámetros, notas, velocidades y un sample aleatorio (incluido uno a 0 dBFS con DC), la salida es finita y está en `[-1, 1]`.

### Implementación

- [x] T048 [US5] Lector de cola y fundido de research R7 (re-disparo, robo y swap usan el mismo mecanismo) y la ganancia de velocidad en `crates/sinte-core/src/sampler/{voice,engine}.rs`, y el control VELOCITY en el panel AMP (`crates/sinte-gui/src/sampler/panels/amp.rs`) (T045–T047 en verde).

**Checkpoint**: Historias 1–5 funcionan; el motor está completo.

---

## Phase 8: Historia 6 — Render offline determinista (P1)

**Goal**: `sinte-sampler render` produce siempre el mismo WAV para los mismos argumentos.

**Independent Test**: dos ejecuciones idénticas dan archivos idénticos byte a byte; entradas inválidas
fallan sin escribir nada (Historia 6, SC-1407).

### Tests

- [x] T049 [P] [US6] Test e2e `crates/sinte-app/tests/sampler_cli_e2e.rs` (con `assert_cmd`) de [cli.md](contracts/cli.md): `render --sample` con un WAV generado en el test escribe un WAV de `duration + tail` s a la frecuencia pedida; dos ejecuciones iguales dan los mismos bytes; código 1 y mensaje de `SampleError` con un sample inválido, sin crear la salida; código 2 con `--note 128`, `--velocity 0`, `--duration 61`, `--sample-rate 22050`, salida existente sin `--force` y `render` sin `--sample` (hasta la Fase 9 no hay presets).

### Implementación

- [x] T050 [US6] `sinte-sampler render` en `crates/sinte-app/src/sampler/{cli,render}.rs`: validación de opciones, `load_now`, `set_sample_immediate`, Note On en el frame 0 y Note Off en `duration`, escritura con `hound` igual que `sinte render`, y los eventos `render_started`/`render_finished` (T049 en verde). Hasta la Fase 9, `--sample` es obligatorio: sin él, código 2; la Fase 9 añade `--preset`.

**Checkpoint**: Historias 1–6 funcionan; la parte P1 está completa.

---

## Phase 9: Historia 8 — Guardar y cargar presets (P2)

**Goal**: presets `sinte-sampler-preset` v1 con la referencia al sample, barra PRESET y 4 presets de
fábrica que suenan sin descargar nada.

**Independent Test**: guardar un preset, cambiar todo, cargarlo y comparar todos los valores y el sample
(Historia 8, SC-1409).

### Tests

- [x] T051 [P] [US8] Tests de formato en `crates/sinte-preset/src/sampler/format.rs` ([preset-format.md](contracts/preset-format.md)): ida y vuelta exacta `from_json(to_json(p)) == p`; `sample` acepta solo `null`, `{"path": …}` con «UTF-8, absoluta, `≤ MAX_SAMPLE_PATH_BYTES` (4096)» y `{"factory": "sine" | "pluck" | "pad" | "bass"}`; rutas relativas, ids desconocidos y otras formas ⇒ inválido; se rechazan `sinte-preset`, `sinte-drums-kit`, `version` > 1, JSON mal formado y más de 64 KiB; claves ausentes ⇒ defecto, desconocidas ⇒ aviso, fuera de rango ⇒ saturadas.
- [x] T052 [P] [US8] Test en `crates/sinte-preset/src/sampler/factory.rs`: los cuatro samples incrustados se decodifican con `read_wav` (mono, 48 kHz, 16 bits, ≤ 3 s) y los cuatro presets de fábrica de la tabla de [preset-format.md](contracts/preset-format.md#presets-de-fábrica-research-r10) existen con su sample y modo.
- [x] T053 [P] [US8] Test en `crates/sinte-preset/src/sampler/loader.rs`: cargar un preset cuya ruta no existe aplica los parámetros y deja `status() = Missing { name }`, con el sample anterior descargado (silencio) (FR-1463).

### Implementación

- [x] T054 [US8] Generar los 4 WAV de fábrica en `assets/samples/{sine,pluck,pad,bass}.wav` con un script `scripts/make-factory-samples.sh` que use `sinte render` (mono, 48 kHz, 16 bits, ≤ 3 s, ≤ 1 MiB en total) y documentar en el script qué preset y nota genera cada uno.
- [x] T055 [US8] `SamplerFormat: PresetFormat` y `SamplerPreset` en `crates/sinte-preset/src/sampler/format.rs`, y los samples y presets de fábrica con `include_bytes!` en `crates/sinte-preset/src/sampler/factory.rs`; `load_factory` en `wav.rs` (T051 y T052 en verde).
- [x] T056 [US8] Aplicar un preset al cargarlo: parámetros al `SamplerShared` y `SampleRef` al `SampleLoader` (`request` en la GUI, `load_now` en el CLI), con `Missing`/`Failed` según FR-1463, en `crates/sinte-preset/src/sampler/loader.rs` (T053 en verde).
- [x] T057 [US8] Barra PRESET `PresetBar<SamplerFormat>` en `SamplerApp` (`crates/sinte-gui/src/sampler/app.rs`), con presets de usuario en `<dir de presets>/sampler/`; guardar una ruta no representable en UTF-8 muestra el error de `PathNotUtf8`.
- [x] T058 [P] [US8] `sinte-sampler presets` y `render --preset <NOMBRE|RUTA>` completo en `crates/sinte-app/src/sampler/{cli,render}.rs`, con sus casos en `crates/sinte-app/tests/sampler_cli_e2e.rs` (incluido `render --preset "Warm Pad"` dos veces con los mismos bytes, y código 2 con un preset de usuario sin sample y sin `--sample`).

**Checkpoint**: Historias 1–6 y 8 funcionan.

---

## Phase 10: Historia 7 — Usarlo dentro del DAW (P2)

**Goal**: plugin «Sinte Sampler» CLAP/VST3 con 32 parámetros automatizables y el estado con la ruta del
sample.

**Independent Test**: un anfitrión de pruebas carga el plugin, carga un sample, guarda el estado, crea otra
instancia, restaura y renderiza: mismos bytes (Historia 7).

### Tests

- [x] T059 [P] [US7] Test de contrato `crates/sinte-plugin/tests/sampler_host.rs` con `clack-host`: los seis puntos de [plugin.md](contracts/plugin.md#pruebas-de-contrato-anfitrión-clack-host-en-proceso), incluidos que «Sinte» y «Sinte Drums» mantienen descriptor y parámetros, que `deactivate` → `activate` a otra frecuencia (44,1 → 96 kHz) mantiene el tono correcto sin un `sample_loaded` nuevo (caso límite de cambio de frecuencia), el estado con ruta inexistente (`Missing` y silencio) y `process` sin reservas ni locks con 50 swaps pedidos durante el render.

### Implementación

- [x] T060 [US7] `crates/sinte-plugin/src/sampler/{mod,plugin,params,extensions}.rs`: descriptor `rs.sinte.sampler` («Sinte Sampler», características `instrument`, `sampler`, `stereo`), 32 parámetros con id = `SamplerParamId::index()` y el saneado de `params.rs`, puertos de notas y audio, y el ciclo de vida de la tabla de [plugin.md](contracts/plugin.md#ciclo-de-vida) (`activate` recrea `Sampler` con `loader.current()`); `process` cumple las reglas del callback de audio.
- [x] T061 [US7] Estado en `crates/sinte-plugin/src/sampler/state.rs`: guardar el `SamplerPreset` actual (≤ 64 KiB) y, al cargar, aplicar parámetros y `load_now` del sample en el hilo principal; estado inválido ⇒ rechazado sin cambios.
- [x] T062 [US7] Tercer descriptor en la fábrica de `crates/sinte-plugin/src/entry.rs` y editor con el panel de `sinte_gui::sampler` (LOAD con `rfd` en el hilo principal; sin arrastrar y soltar, FR-1454) (T059 en verde).

**Checkpoint**: Historias 1–8 funcionan.

---

## Phase 11: Historia 9 — Una pista SAMPLER en el Studio (P3)

**Goal**: pistas SAMPLER en Sinte Studio, con su sonido y su sample por ruta en el proyecto.

**Independent Test**: añadir una pista SAMPLER, cargar un sample, grabar un clip, guardar, reabrir y
renderizar dos veces: suena igual y los WAV son idénticos (Historia 9).

### Tests

- [x] T063 [P] [US9] Tests en `crates/sinte-preset/src/studio/format/tests.rs`: ida y vuelta de un proyecto con una pista `"kind": "sampler"` y su preset en `"sound"`; un proyecto sin pistas SAMPLER se lee y se escribe exactamente igual que antes (los tests existentes no cambian).
- [x] T064 [P] [US9] Tests en `crates/sinte-core/src/studio/engine/tests.rs` y `crates/sinte-core/tests/studio_properties.rs`: una ranura de tipo `Sampler` toca su sample, respeta MUTE, SOLO, LEVEL y PAN, y no reserva memoria en `render` (también con un swap de sample entre bloques).
- [x] T065 [P] [US9] Caso nuevo en `crates/sinte-app/tests/studio_cli_e2e.rs`: `sinte-studio render` de un proyecto con una pista SAMPLER (sample en `tempdir`) dos veces da los mismos bytes; con el WAV borrado, el render termina con aviso y la pista en silencio.

### Implementación

- [x] T066 [US9] `TrackKind::Sampler` (`code()` = 3, porque el 2 ya es Drums; `ALL` con 3 tipos) en `crates/sinte-core/src/studio/shared.rs`; `Sampler` y su `SampleLink` en cada ranura de `crates/sinte-core/src/studio/engine.rs`, creados en `StudioEngine::new` (T064 en verde).
- [x] T067 [US9] `Sound::Sampler(SamplerPreset)` en `crates/sinte-preset/src/studio/format.rs` y carga de los samples con `load_now` al abrir el proyecto, antes de arrancar el audio y en el render (T063 y T065 en verde).
- [x] T068 [US9] Añadir pistas SAMPLER y su panel EDIT (el panel de `sinte_gui::sampler`) en `crates/sinte-gui/src/studio/` (`panels/tracks.rs`, `app.rs`), con un `SampleLoader` por pista; el test de interfaz del Studio sigue en verde.

**Checkpoint**: todas las historias funcionan.

---

## Phase 12: Polish & Cross-Cutting

- [x] T069 [P] Benchmark `crates/sinte-core/benches/sampler.rs` (SC-1408, SC-1404): 8 voces con el sample más largo admitido en bloques de 512 frames frente a `Engine` con 8 voces, y el tiempo de `read_wav` de un WAV estéreo de 60 s a 48 kHz; anotar los resultados en `research.md`. Si el sampler es más caro o la carga pasa de 1 s, optimizar antes de cerrar la spec.
- [x] T070 [P] `make cov`: `sinte-core` ≥ 85 % de líneas con `sampler` y `voice_alloc` incluidos; añadir tests donde falte.
- [x] T071 [P] `Makefile`: objetivos `sampler-run`, `sampler-render` y `sampler-smoke` (como los de Drums); `.github/workflows/ci.yml`: paso de smoke de GUI de `sinte-sampler` en el job `gui-smoke`, con su captura en el artefacto.
- [x] T072 [P] README (`README.md`): sección «Sinte Sampler» (características, formatos admitidos y límites, uso rápido, render, plugin, la nota de memoria del plan) y fila de la spec 014 en la tabla de artefactos.
- [x] T073 Ejecutar entero [quickstart.md](quickstart.md) (pasos 1–7; smoke de la GUI fuera del sandbox) y dejar registrado el resultado en `specs/014-sinte-sampler/quickstart.md`, con la medida de **SC-1410**: una persona que no ha visto la app carga un sonido y toca una melodía; se cronometra desde que abre la app y el objetivo es menos de 1 minuto.
- [x] T074 `make fmt lint test cov deny audit` en verde y Sinte, Sinte Drums y Sinte Studio sin cambios de comportamiento (SC-1411).
- [ ] T075 (pendiente: necesita un DAW y Windows / macOS) Prueba manual en un DAW (Bitwig / Reaper / Ardour) y en Windows y macOS: la sección 5 de [quickstart.md](quickstart.md), incluido el diálogo LOAD de `rfd` dentro del editor del plugin. Si no se puede hacer en esta spec, queda pendiente igual que T082 de la spec 009.

---

## Dependencies & Execution Order

```text
Setup (T001–T003)
   │            └── T001 bloquea T027 (diálogo en la app) y la Fase 10 (plugin)
Foundational (T004–T012)
   │
US1 (T013–T028) ──┬── US2 (T029–T034)
                  ├── US3 (T035–T041) ── US4 (T042–T044)
                  ├── US5 (T045–T048)   (necesita T038 de US3 para START/END)
                  └── US6 (T049–T050)
US8 (T051–T058): necesita US1 y US6 (render --preset)
US7 (T059–T062): necesita US8 (estado = preset) y T001
US9 (T063–T068): necesita US8
Polish (T069–T075): al final
```

- Dentro de cada historia: los tests primero (deben fallar), después la implementación y después la
  refactorización.
- T008 (refactor de `voice_alloc`) va antes que cualquier código del motor del sampler.
- US2, US3, US5 y US6 solo dependen de US1 (y US5 de T038) y pueden ir en paralelo si se reparten.

## Parallel Examples

- **Foundational**: T004, T005, T006 y T007 (tests) a la vez; después T009, T010 y T011 a la vez.
- **US1**: T013, T014, T015, T016 y T017 a la vez; T019 y T025 mientras se hacen T020–T022.
- **US2**: T029, T030, T031 y T032 a la vez.
- **US3**: T035, T036 y T037 a la vez; T040 en paralelo con T039.
- **US8**: T051, T052 y T053 a la vez; T058 en paralelo con T057.
- **US9**: T063, T064 y T065 a la vez.

## Implementation Strategy

1. **MVP = Setup + Foundational + US1**: un WAV se carga y se toca, en la app y offline.
2. **+ US2, US3, US4, US5 y US6**: sampler completo, seguro y con render determinista: la primera versión
   útil fuera del DAW.
3. **+ US8 y US7**: presets de fábrica y de usuario, y plugin.
4. **+ US9**: pista SAMPLER en el Studio.
5. **Polish**: rendimiento, cobertura, CI, README y pruebas manuales.

Cada checkpoint es un punto de entrega con `make fmt lint test` en verde.
