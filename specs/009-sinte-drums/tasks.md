---
description: "Lista de tareas de la spec 009: caja de ritmos «Sinte Drums»"
---

# Tasks: Caja de ritmos «Sinte Drums» (009)

**Input**: documentos de diseño en `specs/009-sinte-drums/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: obligatorios. El Principio IV de la constitución exige TDD: en cada tarea de implementación,
el test se escribe primero, se ve fallar, se implementa y se refactoriza. Las tareas de test van antes
que las de implementación de su historia.

**Organization**: una fase por historia de usuario de la spec, en orden de prioridad. Las rutas son
relativas a la raíz del repositorio.

**Regla para cada tarea**: termina con `make fmt lint test` en verde y con las pruebas de Sinte **sin
modificar** (SC-909). Las decisiones de bajo nivel están en [plan.md](plan.md#decisiones-de-bajo-nivel-fijadas-no-negociables-para-los-agentes):
no se improvisan.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: se puede hacer en paralelo (archivos distintos, sin dependencias pendientes)
- **[USn]**: historia de la spec (Historia n)

---

## Phase 1: Setup

**Purpose**: despejar el único riesgo técnico abierto y preparar el esqueleto.

- [x] T001 Spike de research R3: en una rama desechable, sustituir `SinglePluginEntry<SintePlugin>` en `crates/sinte-plugin/src/lib.rs` por una entrada con dos descriptores (el segundo, un plugin vacío `rs.sinte.drums`) **sin escribir `unsafe`**, y comprobar con `clack-host` y con el binario empaquetado que la fábrica CLAP lista las dos clases y que `clap-wrapper` expone dos clases VST3. Anotar el resultado en `specs/009-sinte-drums/research.md` (R3, «Verificación»). Si falla, aplicar el plan B de R3: crate `sinte-drums-plugin` + enmienda 1.3.0 de `.specify/memory/constitution.md` (Principios III y V), y actualizar `plan.md` antes de seguir con la Fase 8.
- [x] T002 [P] Añadir a `crates/sinte-core/src/constants.rs` las constantes de [contracts/core-api.md](contracts/core-api.md#constantes-nuevas-constantsrs) (`DRUM_TRACKS = 8`, `DRUM_STEPS = 16`, `DRUM_PATTERNS = 16`, `DRUM_DECLICK_MS = 3.0`, `DRUM_SEQ_VELOCITY = 100`, `DRUM_VELOCITY_RANGE_DB = 36.0`, `DRUM_PATTERN_NOTE_FIRST = 12`, `MIN_TEMPO_BPM = 40.0`, `MAX_TEMPO_BPM = 300.0`, `MIN_SWING = 0.5`, `MAX_SWING = 0.75`, `CLAP_BURSTS = 4`, `HAT_PARTIALS = 6`, `KICK_PITCH_ENV_MS = 30.0`, `TOM_SWEEP_MS = 20.0`), con documentación `///`.
- [x] T003 [P] Crear el esqueleto vacío y documentado de `crates/sinte-core/src/drums/mod.rs` (submódulos `track`, `params`, `pattern`, `shared`, `sequencer`, `machine` y `voices/`), declararlo en `crates/sinte-core/src/lib.rs` y añadir `[[bin]] name = "sinte-drums"` con `crates/sinte-app/src/bin/sinte-drums.rs` (de momento solo imprime la ayuda de `clap`).

---

## Phase 2: Foundational (bloquea todas las historias)

**Purpose**: las cuatro generalizaciones de research R2 y los tipos de dominio de la caja.

**⚠️ CRITICAL**: ninguna historia empieza hasta terminar esta fase; las pruebas de Sinte siguen en verde sin tocarlas.

### Tests

- [x] T004 [P] Test de contrato `crates/sinte-core/tests/instrument_contract.rs`: una función genérica sobre `I: Instrument` comprueba que (a) `render` produce valores finitos en `[-1, 1]` y (b) el resultado no depende de cómo se parte el render (bloques de 1, 37, 64 y 512 frames). De momento solo se instancia con `Engine`.
- [x] T005 [P] Tests unitarios de `DrumParamId` en `crates/sinte-core/src/drums/params.rs`: 62 ids, `index()` igual a la posición en `ALL`, claves únicas con ida y vuelta por `from_key`, y que cada `spec()` coincide con la tabla de [data-model.md](data-model.md#parámetros-drumparamid-62-en-total--64-por-la-máscara-de-edición) (rango, defecto, curva y unidad).
- [x] T006 [P] Tests unitarios de `PatternBank` en `crates/sinte-core/src/drums/pattern.rs`: banco vacío al crearse; `set_step`/`step` de ida y vuelta para las 16 × 8 × 16 posiciones; el valor de 2 bits `3` se lee como `Off`; `pattern`/`set_pattern` copian las 8 filas sin tocar otros patrones; `Step::next` hace `Off → Normal → Accent → Off`.
- [x] T007 [P] Tests unitarios de `Track` en `crates/sinte-core/src/drums/track.rs`: `from_gm_note` para 36 38 39 42 46 45 50 37 y `None` para el resto; `gm_note` es su inversa; `pattern_for_note` da 12..=27 → 0..16 y `None` fuera.

### Implementación

- [x] T008 Generalizar los parámetros en `crates/sinte-core/src/params.rs` y `crates/sinte-core/src/param_store.rs`: trait `ParamTable` (ver [core-api](contracts/core-api.md)), `ParamSpec<Id = ParamId>`, `ParamStore<Id: ParamTable = ParamId>` con un `const` assert `Id::COUNT <= 64`, y `ParamSource` con `type Snapshot` (`OscillatorParams` para `ParamStore<ParamId>`). Ajustar los usos en `sinte-gui`, `sinte-preset`, `sinte-audio`, `sinte-app` y `sinte-plugin` sin cambiar su comportamiento. Además, hacer genéricos sobre `Id: ParamTable` (con `Id = ParamId` por defecto) los widgets y el formato de la GUI, para que la caja los reutilice sin copiarlos (Principios V e IX): `Knob` en `crates/sinte-gui/src/widgets/knob.rs`, `drive_param` en `crates/sinte-gui/src/widgets/mod.rs` y `format_value` en `crates/sinte-gui/src/format.rs`. Los casos `Choice` que hoy comparan `spec.id == ParamId::…` pasan a una función de etiquetas por tabla, y los tests actuales de `format.rs` y `knob.rs` siguen sin cambios.
- [x] T009 Crear `crates/sinte-core/src/instrument.rs` con el trait `Instrument` (`Params`, `set_params`, `handle_event`, `render`, `active_voices`), implementarlo para `Engine` en `crates/sinte-core/src/engine.rs` y reexportarlo en `lib.rs` (T004 pasa a verde).
- [x] T010 Hacer `AudioProcessor<I: Instrument, P: ParamSource<Snapshot = I::Params>>` en `crates/sinte-audio/src/processor.rs` y `start_output` genérico en `crates/sinte-audio/src/cpal_backend.rs`; `sinte-app` sigue instanciando `Engine` + `ParamStore`. `crates/sinte-audio/tests/processor_contract.rs` sin cambios y en verde.
- [x] T011 [P] Implementar `Track`, `Step`, `StepIndex`, `PatternIndex`, `Velocity` y `pattern_for_note` en `crates/sinte-core/src/drums/track.rs` (T007 en verde).
- [x] T012 [P] Implementar `DrumParamId` (62 variantes, en el orden de las tablas de data-model), sus `ParamSpec` e `impl ParamTable`, y `DrumParams` (instantánea tipada) en `crates/sinte-core/src/drums/params.rs`. `seq` tiene defecto 0 (es lo que el anfitrión ve como valor por defecto) y la app suelta lo pone a 1 al arrancar. Añadir `Unit::Bpm` a `Unit` en `crates/sinte-core/src/params.rs`, que se muestra como «120.0 BPM» (un decimal) en `format_value`, con su test (T005 en verde).
- [x] T013 [P] Implementar `PatternBank` (`[AtomicU32; 128]`, fila = `patrón · 8 + pista`, 2 bits por paso, `Ordering::Relaxed`) en `crates/sinte-core/src/drums/pattern.rs` (T006 en verde).
- [x] T014 Implementar `DrumShared` en `crates/sinte-core/src/drums/shared.rs`: `params`, `bank`, `play_request: AtomicBool`, `now_step: AtomicU8` (`0xFF` = parado), `now_pattern: AtomicU8`, `metrics: Arc<EngineMetrics>`, e `impl ParamSource` con `Snapshot = DrumParams`. Test unitario: la instantánea refleja `params.set`.

**Checkpoint**: Sinte sigue igual y los tipos de la caja existen. Las historias pueden empezar.

---

## Phase 3: Historia 1 — Programar un patrón y oírlo en bucle (P1) 🎯 MVP

**Goal**: 8 instrumentos sintetizados, el secuenciador de 16 pasos con reloj propio exacto y la app
suelta con la rejilla y PLAY/STOP.

**Independent Test**: kick en 1-5-9-13 y hat en los pares a 120 BPM / 48 kHz. El render offline pone cada
golpe en `(paso − 1) × 6000` y la app lo hace sonar al pulsar `espacio`.

### Tests

- [x] T015 [P] [US1] Tests unitarios del reloj propio en `crates/sinte-core/src/drums/sequencer.rs`: a 120 BPM / 48 kHz, el paso `k` empieza en el frame `6000·k`; a 133 BPM / 44,1 kHz coincide con `round_half_even(k·F)` hasta `k = 10⁶`; un cambio de tempo re-ancla en el siguiente límite de paso; PLAY dispara el paso 0 en el primer frame del bloque siguiente; STOP no dispara más pasos.
- [x] T016 [P] [US1] Tests unitarios de cada voz en `crates/sinte-core/src/drums/voices/{kick,snare,clap,hat,tom,rim}.rs`: tras disparar, la salida es no nula, finita y acotada, y cae a silencio (`< 1e-4`) antes de `DECAY · 10` ms; volver a disparar no produce saltos mayores que el del fundido de `DRUM_DECLICK_MS`.
- [x] T017 [P] [US1] Test de integración `crates/sinte-core/tests/drums_timing.rs` (SC-901): 10 minutos a 120 BPM / 48 kHz con SWING 50 %, detectando el inicio de cada golpe del kick por umbral sobre un render con un único paso por compás; error 0 frames en todos.
- [x] T018 [P] [US1] Test de la rejilla en `crates/sinte-gui/src/drums/panels/grid.rs`: un clic sobre la celda (pista, paso) llama a `PatternBank::set_step` con `Step::next` y la celda refleja `now_step`; test de layout en `crates/sinte-gui/src/layout/drums.rs`: 128 celdas de al menos 24 × 24, sin solapes, dentro del lienzo de 1120 × 760.

### Implementación

- [x] T019 [P] [US1] KICK en `crates/sinte-core/src/drums/voices/kick.rs`: seno con frecuencia `tune · 2^(punch · 4 · e_p)` (`e_p` exponencial de `KICK_PITCH_ENV_MS`), amplitud exponencial (DECAY) y DRIVE = `filter::soft_saturate` con ganancia 1–8 (research R7).
- [x] T020 [P] [US1] SNARE en `crates/sinte-core/src/drums/voices/snare.rs`: senos a `tune` y `tune · 1.62` más ruido por `Svf` paso alto (TONE → 1–12 kHz), mezclados por SNAPPY.
- [x] T021 [P] [US1] CLAP en `crates/sinte-core/src/drums/voices/clap.rs`: ruido por `Svf` paso banda (TONE), `CLAP_BURSTS` ráfagas separadas SPREAD ms y una cola (DECAY).
- [x] T022 [P] [US1] HAT en `crates/sinte-core/src/drums/voices/hat.rs` (un tipo para cerrado y abierto): `HAT_PARTIALS` cuadradas a razones metálicas fijas desplazadas `tune` st, más ruido por `Svf` paso alto (TONE), con caída exponencial.
- [x] T023 [P] [US1] TOM en `crates/sinte-core/src/drums/voices/tom.rs` (un tipo para el grave y el agudo): seno con barrido de 1 octava a `tune` en `TOM_SWEEP_MS`, con caída exponencial.
- [x] T024 [P] [US1] RIM SHOT en `crates/sinte-core/src/drums/voices/rim.rs`: seno a `tune` de 5 ms y ráfaga de ruido de 2 ms por `Svf` paso banda (TONE).
- [x] T025 [US1] `enum DrumVoice` en `crates/sinte-core/src/drums/voices/mod.rs`, sin `Box` ni `dyn`: `trigger(gain)`, `next_sample()`, `is_idle()`, declick de `DRUM_DECLICK_MS` y ruido con semilla `seed ^ track_index` (T016 en verde).
- [x] T026 [US1] Reloj propio del `Sequencer` en `crates/sinte-core/src/drums/sequencer.rs`: ancla `(u64 frame, u64 paso)`, `F = sr·60/(bpm·4)` en `f64`, `round_half_even` absoluto, y el cast auditado en la única función `frames_until` (research R4) (T015 en verde).
- [x] T027 [US1] `DrumMachine` en `crates/sinte-core/src/drums/machine.rs`: 8 voces, secuenciador, troceado del bloque en el frame exacto de cada paso, lectura de la fila del `PatternBank` al disparar, `play_request` leído al inicio de cada bloque, publicación de `now_step`/`now_pattern`, panorama con `engine::pan_gains`, LEVEL, MUTE/SOLO (FR-903: con algún SOLO activo suenan solo las pistas con SOLO; MUTE gana a SOLO), VOLUME, limitador `shaper::soft_knee` e `impl Instrument`. Añadir `DrumMachine` al test de contrato T004 (T017 en verde).
- [x] T028 [P] [US1] `StepCell` en `crates/sinte-gui/src/widgets/step.rs`, solo con tokens de `theme.rs` (`CONTROL` apagado, acento de la pista para normal, `TEXT` para acento, borde `TEXT_DIM` para el paso en curso); añadir sus colores al test de contraste existente (≥ 3:1).
- [x] T029 [US1] Layout de la caja en `crates/sinte-gui/src/layout/drums.rs`: convertir `layout.rs` en `layout/mod.rs` sin cambiar ninguna constante de Sinte. Zonas: HEADER, SEQUENCER, GRID (16 × 8), INSTRUMENTS (8 columnas), MIX, OUTPUT, PRESET (T018 layout en verde).
- [x] T030 [US1] `DrumsApp` en `crates/sinte-gui/src/drums/app.rs` y paneles `crates/sinte-gui/src/drums/panels/{sequencer,grid}.rs`: rejilla con `StepCell`, SEQ, PLAY/STOP (`request_play`), `espacio` = PLAY/STOP (salvo con un texto en edición), selector de patrón 1–16 (control del parámetro `pattern`, que muestra el patrón activo y el que está en espera; FR-911, FR-930), indicador de paso y la cabecera de Sinte reutilizada (audio, MIDI, carga DSP). Repintado rápido solo mientras suena (FR-934, `refresh_period`) (T018 en verde).
- [x] T031 [US1] Composición de la app en `crates/sinte-app/src/drums/run.rs` y `crates/sinte-app/src/bin/sinte-drums.rs`: `DrumShared`, `DrumMachine`, `AudioProcessor`, MIDI, monitor, logging y `play` con `--midi-port`, `--no-midi`, `--metrics-interval` y `--screenshot` ([contracts/cli.md](contracts/cli.md)).
- [x] T032 [US1] `make drums-run` y `make drums-smoke` en `Makefile` (captura de pantalla como `make smoke`) y verificación manual del paso 4.1–4.2 de [quickstart.md](quickstart.md).

**Checkpoint**: MVP. La caja suena en bucle con la temporización exacta.

---

## Phase 4: Historia 2 — Dar forma a cada instrumento (P1)

**Goal**: los 24 controles de sonido y la mezcla, con suavizado y choke.

**Independent Test**: un único instrumento en bucle; cada control de extremo a extremo cambia el sonido en
su sentido, sin discontinuidades.

### Tests

- [x] T033 [P] [US2] Tests en `crates/sinte-core/src/drums/machine.rs`: subir TUNE sube la frecuencia dominante (cruces por cero) en KICK, SNARE, TOM y RIM; subir DECAY alarga el tiempo hasta −60 dB en las 8 pistas; mover un control a mitad de golpe no produce diferencias entre muestras consecutivas mayores que con el control quieto + 10 % (sin zipper).
- [x] T034 [P] [US2] Test de choke en `crates/sinte-core/src/drums/machine.rs`: el OPEN HAT sonando cae a 0 en `DRUM_DECLICK_MS` cuando suena el CLOSED HAT, sin saltos mayores que el del fundido.
- [x] T035 [P] [US2] Test de la interfaz en `crates/sinte-gui/src/drums/app.rs`: cada `DrumParamId` salvo `tempo`, `swing` y `accent` (que llegan en T044, donde el test se amplía a los 62) tiene exactamente un control, ningún control se solapa con otro y todas las zonas interactivas miden ≥ 24 × 24 (mismo test que el de Sinte, de la spec 007).

### Implementación

- [x] T036 [US2] `Smoother` por parámetro continuo y `set_params_immediate` en `crates/sinte-core/src/drums/machine.rs`; los controles de sonido (TUNE, DECAY, TONE…) se leen al disparar cada golpe; LEVEL, PAN, MUTE/SOLO y VOLUME se aplican por muestra a través del `Smoother` (T033 en verde). *Nota de implementación: TONE no se suaviza por muestra; un cambio se oye en el golpe siguiente, como en una caja analógica.*
- [x] T037 [US2] Choke CLOSED HAT → OPEN HAT en `crates/sinte-core/src/drums/machine.rs` (T034 en verde).
- [x] T038 [US2] Paneles `crates/sinte-gui/src/drums/panels/{instruments,mix,output}.rs`: perillas de `widgets/knob.rs` con valor y unidad, MUTE/SOLO con el botón de estado existente, medidor estéreo de `widgets/meter.rs`, siempre con `drive_param` y la interacción común (T035 en verde).

**Checkpoint**: Historias 1 y 2 funcionan.

---

## Phase 5: Historia 3 — Acentos y swing (P1)

**Goal**: pasos con acento y SWING global.

**Independent Test**: render de un hat en las 16 semicorcheas, con acentos alternos y SWING 66 %; se miden
picos y posiciones.

### Tests

- [x] T039 [P] [US3] Tests del swing en `crates/sinte-core/src/drums/sequencer.rs`: con 50 % todos los pasos están a `F`; con S % los pasos pares (1-based) se retrasan `(S − 0.5) · 2 · F` y los impares no se mueven; a 300 BPM y 75 % ningún paso se pierde ni cambia de orden.
- [x] T040 [P] [US3] Extender `crates/sinte-core/tests/drums_timing.rs` (SC-901) con SWING 66 % y 75 %: error 0 frames en 10 minutos.
- [x] T041 [P] [US3] Test del acento en `crates/sinte-core/src/drums/machine.rs`: con ACCENT > 0, el pico de un paso `Accent` es mayor que el de un `Normal` del mismo instrumento; con ACCENT = 0 son iguales.

### Implementación

- [x] T042 [US3] Swing en `crates/sinte-core/src/drums/sequencer.rs` (research R4) (T039 y T040 en verde).
- [x] T043 [US3] Acento en `crates/sinte-core/src/drums/machine.rs`: los pasos disparan con `DRUM_SEQ_VELOCITY` y el acento multiplica por `1 + ACCENT` (research R8) (T041 en verde).
- [x] T044 [US3] Controles TEMPO, SWING y ACCENT en `crates/sinte-gui/src/drums/panels/sequencer.rs`, con valor y unidad (BPM, %), y ampliar el test T035 a los 62 `DrumParamId` (un control por parámetro, sin solapes, ≥ 24 × 24).

**Checkpoint**: Historias 1–3 funcionan.

---

## Phase 6: Historia 4 — Render offline determinista (P1)

**Goal**: `sinte-drums render` produce WAV deterministas y valida sus argumentos.

**Independent Test**: dos renders con los mismos argumentos son idénticos byte a byte.

### Tests

- [x] T045 [P] [US4] Test de integración `crates/sinte-core/tests/drums_render.rs` (SC-903): dos `DrumMachine` con la misma semilla, el mismo kit y el mismo patrón producen muestras idénticas bit a bit con bloques de 64 y de 512.
- [x] T046 [P] [US4] Proptest `crates/sinte-core/tests/drums_properties.rs` (SC-902): para cualquier combinación válida de los 62 parámetros, cualquier banco y velocidades 1–127, la salida es finita y está dentro de `[-1, 1]`.
- [x] T047 [P] [US4] Tests e2e `crates/sinte-app/tests/drums_cli_e2e.rs` según [contracts/cli.md](contracts/cli.md): duración = `bars · 16 · F / sr + tail`; `--tempo`, `--swing` y `--pattern` sustituyen los valores del kit; código 2 con mensaje en español y sin archivo para tempo, swing, patrón o frecuencia fuera de rango, para `bars` que superen 60 s y para un archivo existente sin `--force`; dos ejecuciones dan el mismo SHA-256.

### Implementación

- [x] T048 [US4] `crates/sinte-app/src/drums/cli.rs` (`clap`: `play`, `render`, `presets`, `devices` y las opciones globales de `sinte`) y `crates/sinte-app/src/drums/render.rs` (`DrumRenderRequest` validado, reutilizando `MAX_RENDER_SECONDS`, `MAX_TAIL_SECONDS`, `validate_output` y la escritura WAV de `crates/sinte-app/src/render.rs`). Sin `--preset` se usa el kit `Init` en memoria; la carga por nombre llega en la Historia 7 (T047 en verde salvo los casos de `--preset`).
- [x] T049 [US4] Eventos `render_started` y `render_finished` con los campos de [contracts/logging-events.md](contracts/logging-events.md), y `make drums-render` en `Makefile`.

**Checkpoint**: MVP offline completo (Historias 1–4).

---

## Phase 7: Historia 6 — La fuerza del golpe se oye (P1)

*(Va antes que la Historia 5 porque el plugin la necesita para sus pruebas de contrato.)*

**Goal**: notas MIDI del mapa GM con velocidad.

**Independent Test**: el mismo instrumento con velocidades 1, 32, 64, 100 y 127; el pico crece.

### Tests

- [x] T050 [P] [US6] Tests en `crates/sinte-core/src/drums/machine.rs` (SC-907): el pico crece de forma estricta con la velocidad en las 8 pistas; con velocidad 0 (Note Off por la frontera) no suena nada; Note Off no corta el golpe; velocidad 127 + acento máximo en las 8 pistas a la vez no sale de `[-1, 1]`.

### Implementación

- [x] T051 [US6] `handle_event` en `crates/sinte-core/src/drums/machine.rs`: Note On del mapa GM → disparo con ganancia `10^((v/127 − 1) · 36/20)`; notas 12–27 → patrón en espera (FR-924); el resto y Note Off se ignoran; `AllNotesOff` no corta las colas (T050 en verde).

**Checkpoint**: Historias 1–4 y 6 funcionan.

---

## Phase 8: Historia 5 — Tocar desde el DAW, siguiendo su tempo y su transporte (P1)

**Goal**: el plugin «Sinte Drums» sigue el transporte del anfitrión, con SEQ y cambio de patrón por nota.

**Independent Test**: el anfitrión de pruebas a 95 BPM arranca en el compás 3, cambia de tempo y salta
atrás; cada golpe cae en su frame.

**Depends on**: T001 (o su plan B), las Fases 2–3 y la 7.

### Tests

- [x] T052 [P] [US5] Tests unitarios del reloj del anfitrión en `crates/sinte-core/src/drums/sequencer.rs`: el frame del paso `n` es el primer `f` con `pos + f/frames_por_negra ≥ n/4` (+ swing); la posición en el compás es `(n − 4·bar_start) mod 16`; tras un salto de más de 1 frame se re-sincroniza sin duplicar ni saltarse el paso de llegada; con `seq = 0` el reloj avanza pero no dispara.
- [x] T053 [P] [US5] Tests unitarios de `HostTransport::new` en `crates/sinte-core/src/drums/sequencer.rs`: un tempo no finito o ≤ 0, o una posición no finita ⇒ `None`; el tempo se satura a 40–300 BPM.
- [x] T054 [P] [US5] Tests del cambio de patrón en `crates/sinte-core/src/drums/machine.rs`: parado ⇒ inmediato; sonando ⇒ en el paso 0 del compás siguiente; si llegan nota y automatización de `pattern` antes de ese paso, gana la última.
- [x] T055 [US5] Tests de contrato `crates/sinte-plugin/tests/drums_host.rs` con `clack-host`: los 7 puntos de [contracts/plugin.md](contracts/plugin.md#pruebas-de-contrato-anfitrión-clack-host-en-proceso), incluido que «Sinte» mantiene su descriptor y sus 35 parámetros.

### Implementación

- [x] T056 [US5] Reloj del anfitrión, `HostTransport`, `set_host_transport` y cambio de patrón en espera, en `crates/sinte-core/src/drums/sequencer.rs` y `crates/sinte-core/src/drums/machine.rs` (research R5) (T052–T054 en verde).
- [x] T057 [US5] Entrada con dos plugins en `crates/sinte-plugin/src/entry.rs` y `crates/sinte-plugin/src/lib.rs`, según el resultado de T001. «Sinte» no cambia.
- [x] T058 [US5] Generalizar primero sobre `Id: ParamTable` (con `Id = ParamId` por defecto) `HostSync` en `crates/sinte-plugin/src/sync.rs` (último valor conocido por parámetro, máscara de gestos, `HostChange<Id>`) y las conversiones de `crates/sinte-plugin/src/params.rs` (`to_host`, `from_host`, `host_range`, `host_value_to_text`, `text_to_host_value`), incluida la lectura de «120 BPM» para `Unit::Bpm`. Los tests de la spec 008 no se modifican. Después, crear `crates/sinte-plugin/src/drums/params.rs`: id = `DrumParamId::index()`, nombre largo en inglés y módulo (Kick … Rim, Sequencer, Output), con el test de ida y vuelta de todo texto mostrado, como en la spec 008. Así el panel de la caja graba automatización como gestos (FR-943).
- [x] T059 [P] [US5] `crates/sinte-plugin/src/drums/transport.rs`: transporte CLAP de `process` y de los eventos de transporte → `HostTransport::new`, con tests de saneado.
- [x] T060 [US5] `crates/sinte-plugin/src/drums/plugin.rs`: descriptor `rs.sinte.drums` («Sinte Drums», `instrument`, `drum-machine`, `stereo`), puertos, proceso exacto a la muestra troceando por eventos de nota, parámetro y transporte, y `seq = 0` al crear la instancia (T055 en verde salvo estado y editor).
- [x] T061 [US5] `crates/sinte-plugin/src/drums/editor.rs`: `DrumsApp` incrustado con tamaño base 1120 × 760 y escala de 60–400 %; TEMPO y PLAY muestran «HOST» cuando manda el anfitrión (FR-933); al cerrar el editor se sueltan las notas del teclado.
- [x] T062 [US5] `scripts/bundle-plugin.sh` y `Makefile` (`plugin`, `plugin-install`): el bundle contiene las dos clases (o, con el plan B, `SinteDrums.clap/.vst3`); comprobar con el binario empaquetado que la fábrica VST3 anuncia «Sinte Drums». En `.github/workflows/release.yml`, publicar también el binario `sinte-drums` (`sinte-drums-<target>`, en la matriz de las tres plataformas, dentro de `SHA256SUMS`, el SBOM y la attestation) y, con el plan B, sus bundles. En `.github/workflows/ci.yml`, añadir el smoke de la GUI de `sinte-drums` al job `gui-smoke`.

**Checkpoint**: todas las historias P1 funcionan.

---

## Phase 9: Historia 7 — Guardar kits y patrones (P2)

**Goal**: kits JSON con su banco de patrones, en la app y en el plugin.

**Independent Test**: guardar, cerrar, reabrir y cargar; todos los valores y pasos coinciden.

### Tests

- [x] T063 [P] [US7] Tests de formato en `crates/sinte-preset/src/drums/format.rs` según [contracts/preset-format.md](contracts/preset-format.md): ida y vuelta exacta (SC-905); `seq` no se escribe y se ignora con aviso; una clave ausente toma su defecto y una desconocida avisa; los valores fuera de rango se saturan; se rechazan otro `format` (incluido `sinte-preset`), una `version` > 1, filas que no tengan exactamente 16 caracteres de `.xX`, un patrón que no tenga 8 filas, más de 16 patrones, JSON roto y más de 64 KiB.
- [x] T064 [P] [US7] Tests de la biblioteca en `crates/sinte-preset/src/library.rs`: `PresetLibrary<DrumKitFormat>` lee y escribe en `<dir>/drums/`, no lista los presets de Sinte y Sinte no lista los kits; el resto de tests de Sinte siguen sin cambios.
- [x] T065 [P] [US7] Test de estado en `crates/sinte-plugin/src/drums/state.rs`: `{"kit": …, "seq": 0|1}` de ida y vuelta; un estado inválido, de más de 64 KiB o de Sinte se rechaza sin cambiar nada.

### Implementación

- [x] T066 [US7] Trait `PresetFormat` en `crates/sinte-preset/src/format.rs` con `PresetLibrary<F = SinteFormat>` en `crates/sinte-preset/src/library.rs`; Sinte se comporta igual (T064 en verde).
- [x] T067 [US7] `DrumKit` y `DrumKitFormat` en `crates/sinte-preset/src/drums/format.rs`: nombre validado con `validate_name` (≤ 48 caracteres), `values: [f32; 61]` sin `seq` y `patterns` 16 × 8 × 16 (T063 en verde).
- [x] T068 [P] [US7] Kits de fábrica `Init` (vacío), `808 Basic`, `Boom Bap`, `House` y `Electro` en `crates/sinte-preset/src/drums/factory.rs`, cada uno con al menos 2 patrones; test de que todos pasan por la ida y vuelta.
- [x] T069 [US7] `PresetBar<F>` en `crates/sinte-gui/src/preset_bar.rs` (◀ ▶, desplegable, SAVE, `*` = modificado, incluido cualquier paso cambiado) e integración en `crates/sinte-gui/src/drums/app.rs`; eventos `kit_loaded`, `kit_saved` y `kit_error`.
- [x] T070 [US7] `--preset` en `crates/sinte-app/src/drums/render.rs` (nombre de fábrica, de usuario o ruta) y comando `presets` en `crates/sinte-app/src/drums/cli.rs` (T047 completo en verde).
- [x] T071 [US7] Estado del plugin en `crates/sinte-plugin/src/drums/state.rs` (T065 en verde, y T055 entero en verde).

**Checkpoint**: Historias 1–7 funcionan.

---

## Phase 10: Historia 8 — Disparar instrumentos a mano (P2)

**Goal**: el teclado del ordenador y los pads MIDI disparan instrumentos y eligen patrones.

**Independent Test**: las notas del mapa y las teclas `A`…`K` suenan en su instrumento, y la nota 13 a mitad
de compás pasa al patrón 2 en el compás siguiente.

### Tests

- [x] T072 [P] [US8] Tests en `crates/sinte-gui/src/drums/keys.rs`: las teclas físicas `A S D F G H J K` dan Note On de la nota GM de las pistas 1–8 con `DRUM_SEQ_VELOCITY`; `espacio` sigue dando PLAY/STOP (lo añadió T030); las repeticiones del sistema y el texto en edición (nombre del kit) no disparan nada.
- [x] T073 [P] [US8] Test en `crates/sinte-core/src/drums/machine.rs`: una nota fuera del mapa y de 12–27 no cambia la salida, y la nota 13 a mitad de compás deja el patrón 2 activo en el paso 0 del compás siguiente.

### Implementación

- [x] T074 [US8] `crates/sinte-gui/src/drums/keys.rs` y su integración en `DrumsApp`, con la tecla visible junto a cada instrumento; `gui_hit_dropped` si la cola está llena (T072 en verde).
- [x] T075 [US8] CLEAR, COPY y PASTE en `crates/sinte-gui/src/drums/panels/sequencer.rs` (FR-935): CLEAR apaga los 128 pasos del patrón en edición, COPY guarda sus 8 filas en el estado de la GUI, PASTE las escribe en el patrón elegido y no hace nada sin un COPY previo; test de la Historia 1, escenario 5.

**Checkpoint**: todas las historias funcionan.

---

## Phase 11: Polish & Cross-Cutting

- [x] T076 [P] Benchmark `crates/sinte-core/benches/drums.rs` (SC-904): 8 pistas disparando a la vez en bloques de 512 frames frente a `Engine` con 8 voces; anotar el resultado en `research.md`. Si es más caro, optimizar antes de cerrar la spec.
- [x] T077 [P] Test de reservas: contador de reservas sobre `DrumMachine::render` (`crates/sinte-core/tests/drums_realtime.rs`) y sobre el `process` de «Sinte Drums» y «Sinte» (`crates/sinte-plugin/tests/realtime_alloc.rs`): 0 reservas, Principio I. *(La spec 008 no llegó a tener ese contador; se añade aquí con `allocation-counter`, ver `research.md`.)*
- [ ] T078 [P] `make cov`: `sinte-core` ≥ 85 % de líneas con `drums` incluido; añadir tests donde falte.
- [x] T079 [P] README (`README.md`): sección «Sinte Drums» (características, uso rápido, render, plugin) y fila de la spec 009 en la tabla de artefactos.
- [ ] T080 Ejecutar entero [quickstart.md](quickstart.md) (pasos 1–5; smoke de la GUI fuera del sandbox) y dejar registrado el resultado en `specs/009-sinte-drums/quickstart.md`, con dos comprobaciones medidas:
  - **SC-908**: una persona que no ha visto la app programa kick, snare y hat y lo oye; se cronometra desde que abre la app y el objetivo es menos de 1 minuto.
  - **SC-904**: 5 minutos con las 8 pistas disparando en cada paso a 300 BPM, con `--metrics-interval 10`; los logs `engine_metrics` muestran `stream_errors = 0` y `peak_load_pct` < 80.
- [ ] T081 `make fmt lint test cov deny audit` en verde y la aplicación y el plugin «Sinte» sin cambios de comportamiento (SC-909); actualizar `.specify/feature.json` si se abre la spec siguiente.
- [ ] T082 Prueba manual en un DAW (Bitwig / Reaper / Ardour) y en Windows y macOS: los pasos de la sección 5 de [quickstart.md](quickstart.md). Queda pendiente igual que T011 de la spec 008.

---

## Dependencies & Execution Order

```text
Setup (T001–T003)
   │            └── T001 bloquea solo la Fase 8 (plugin)
Foundational (T004–T014)
   │
US1 (T015–T032) ──┬── US2 (T033–T038)
                  ├── US3 (T039–T044)
                  ├── US4 (T045–T049)
                  ├── US6 (T050–T051) ── US5 (T052–T062)
                  └── US8 (T072–T075)
US7 (T063–T071): necesita US1 y, para T070/T071, US4 y US5
Polish (T076–T082): al final
```

- Dentro de cada historia: los tests primero (deben fallar), después la implementación y después la
  refactorización.
- Las voces T019–T024 son independientes entre sí. T025 las une.
- US2, US3, US4, US6 y US8 solo dependen de US1 y pueden ir en paralelo si se reparten.

## Parallel Examples

- **Foundational**: T004, T005, T006 y T007 (tests) a la vez; después T011, T012 y T013 a la vez.
- **US1**: T015, T016, T017 y T018 a la vez; después las seis voces T019–T024 a la vez, junto con T028.
- **US5**: T052, T053 y T054 a la vez; T058 y T059 (archivos distintos) mientras se hace T056.
- **US7**: T063, T064 y T065 a la vez; T068 en paralelo con T067.

## Implementation Strategy

1. **MVP = Setup + Foundational + US1**: la caja suena en bucle con la temporización exacta en la app suelta.
2. **+ US2, US3 y US4**: caja completa y render determinista; es la primera versión útil fuera del DAW.
3. **+ US6 y US5**: plugin con sincronía y velocidad.
4. **+ US7 y US8**: kits guardados, teclado, CLEAR/COPY/PASTE.
5. **Polish**: rendimiento, cobertura, README y prueba manual.

Cada checkpoint es un punto de entrega con `make fmt lint test` en verde.
