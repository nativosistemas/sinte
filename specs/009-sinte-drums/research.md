# Research: Caja de ritmos «Sinte Drums» (009)

Cada decisión: **Decisión** · **Por qué** · **Alternativas descartadas**.

## R1. Dónde vive el código (sin crates nuevos)

- **Decisión**: el DSP y el secuenciador van en un módulo nuevo `sinte_core::drums`. El panel va en
  `sinte_gui::drums`, el formato de kit en `sinte_preset::drums`, el binario `sinte-drums` es un segundo
  `[[bin]]` de `sinte-app` y el plugin «Sinte Drums» es un segundo plugin de `sinte-plugin`.
- **Por qué**: el Principio V enumera las capas del workspace y el III limita la excepción de `unsafe` a
  `sinte-plugin`. Así no hace falta ninguna enmienda. El DSP de percusión reutiliza `Noise`, `Svf`,
  `Smoother`, `phase` y `shaper`, que ya están en el core, y queda dentro del gate de cobertura ≥ 85 % de
  `sinte-core` sin tocar el `Makefile`.
- **Alternativas**: crates `sinte-drums`, `sinte-drums-app` y `sinte-drums-plugin`. Son más aislados, pero
  exigen enmendar los Principios III y V (v1.3.0) y duplicar el andamiaje del plugin.

## R2. Reutilizar la infraestructura sin cambiar el comportamiento de Sinte

- **Decisión**: cuatro generalizaciones pequeñas, cada una con un parámetro de tipo por defecto, de forma
  que el código de Sinte compila igual:
  1. trait `ParamTable` (lo implementan `ParamId` y `DrumParamId`), con `ParamSpec<Id = ParamId>` y
     `ParamStore<Id = ParamId>`;
  2. `ParamSource` gana `type Snapshot` (en Sinte, `OscillatorParams`);
  3. trait `Instrument` (lo implementan `Engine` y `DrumMachine`), con `AudioProcessor<I, P>` y
     `start_output` genéricos;
  4. trait `PresetFormat` en `sinte-preset`, con `PresetLibrary<F = SinteFormat>` y `PresetBar<F>`.
- **Por qué**: Principio V-O (extender implementando traits) y DRY. Las pruebas existentes de Sinte no se
  modifican y son la red de SC-909.
- **Alternativas**: copiar `ParamStore`, `AudioProcessor` y `PresetBar` para la caja. Duplica unas 900
  líneas y dos copias divergen.

## R3. Plugin: dos instrumentos, un binario

- **Decisión**: `sinte-plugin` exporta una fábrica CLAP con dos descriptores: `rs.sinte.sinte` (sin
  cambios) y `rs.sinte.drums`. `clack_export_entry!` pasa de `SinglePluginEntry<SintePlugin>` a una
  entrada propia con `PluginFactory`, escrita sin `unsafe`. `clap-wrapper` envuelve las dos clases en VST3.
  Los bundles siguen siendo `Sinte.clap` y `Sinte.vst3`, y el DAW lista «Sinte» y «Sinte Drums».
- **Por qué**: no requiere enmienda (R1) y un solo bundle es lo habitual en fabricantes con varios
  instrumentos.
- **Verificación pendiente (tarea T001, spike)**: las fuentes de `clack` 0.2 no están en la caché local.
  Hay que confirmar que (a) `clack-plugin` 0.2 permite una entrada con varios plugins sin escribir `unsafe`
  y (b) `clap-wrapper` 0.3 expone todas las clases de la fábrica.
- **Verificación (T001, 2026-11-15)**: confirmado en las fuentes.
  - (a) `clack-plugin` 0.2 expone `Entry` + `PluginFactoryImpl` (`plugin_count`, `plugin_descriptor`,
    `create_plugin`) y su `PluginFactoryWrapper`; el propio `SinglePluginEntry` está escrito así con
    `#![deny(unsafe_code)]`, por lo que una entrada con dos plugins no necesita `unsafe`.
  - (b) `clap-wrapper` 0.3.1 (`detail/clap/fsutil.cpp`, `wrapasvst3_entry.cpp`) recorre
    `get_plugin_count()` y crea una clase VST3 por cada descriptor.
  - La comprobación en ejecución (anfitrión en proceso y binario empaquetado) queda en T055 y T062. **No
    hace falta el plan B.**
- **Plan B si falla (a) o (b)**: crate `sinte-drums-plugin` con su propio bundle `SinteDrums.clap/.vst3`
  y enmienda 1.3.0 de los Principios III y V para extenderle la excepción de `sinte-plugin`. Se descarta
  usar features exclusivas en el mismo crate, porque rompen `cargo test --workspace`.

## R4. Reloj del secuenciador sin deriva

- **Decisión**: el reloj propio cuenta frames con un `u64` desde un ancla `(frame_ancla, paso_ancla)`. El
  frame de inicio del paso `k` es `frame_ancla + round_half_even((k − paso_ancla) · F)`, más el retraso de
  swing si el paso es par en notación 1-based (`k` impar en 0-based). `F = sr · 60 / (bpm · 4)` se calcula
  en `f64`. Un cambio de tempo re-ancla en el siguiente límite de paso. El cálculo es absoluto, no
  acumulativo, así que no hay deriva.
- **Swing**: retraso = `(swing − 0.5) · 2 · F` frames. Con 50 % es 0 y con 75 % el par cae a 1,5 pasos de su
  impar. La pareja sigue durando 2 pasos.
- **Por qué**: SC-901 exige 0 frames de error en 10 minutos. Un acumulador en `f32` o `f64` sumado paso a
  paso deriva, y el cálculo absoluto no.
- **Alternativas**: contador de muestras por paso redondeado a entero (deriva en tempos no enteros).
  PPQN de 96 ticks (añade complejidad sin necesidad).

## R5. Sincronía con el transporte del anfitrión

- **Decisión**: en cada `process`, el plugin lee el transporte CLAP (tempo, `song_pos_beats`, `bar_start`,
  `is_playing`) y lo pasa a `DrumMachine::set_host_transport` antes de renderizar. El paso `n` corresponde
  al tiempo `n / 4` en negras, más el swing para los pares. Su frame en el bloque es el primer `f` tal que
  `pos + f / frames_por_negra ≥ objetivo` (ceil). La posición dentro del compás es
  `(n − 4 · bar_start) mod 16`. Si la posición de un bloque difiere de la prevista en más de 1 frame
  (salto o bucle), se re-sincroniza: el siguiente paso es el primero con `objetivo ≥ pos`, sin repetir ni
  saltarse el de llegada. Los eventos de transporte dentro del bloque parten el bloque, igual que las notas.
  Sin datos de transporte se usa el reloj propio (R4).
- **Por qué**: FR-916 y SC-906; el tratamiento es el mismo que ya da el plugin a las notas exactas a la
  muestra (spec 008).
- **Alternativas**: re-sincronizar solo al inicio de compás (se pierde la precisión en los saltos).

## R6. Pasos compartidos entre GUI y audio

- **Decisión**: `PatternBank` = `[AtomicU32; 16 × 8]`, una palabra por (patrón, pista), con 16 pasos de
  2 bits cada uno (00 apagado, 01 normal, 10 acento). La GUI escribe con `store(Relaxed)` y el audio lee la
  fila al disparar cada paso. CLEAR, COPY y PASTE se hacen en el hilo de la GUI (PASTE son 8 `store`). El
  audio publica el paso y el patrón en curso en `AtomicU8` para el indicador.
- **Por qué**: el Principio I solo admite atómicos y colas SPSC. Una palabra por fila hace que una pista se
  lea siempre entera. Un PASTE a mitad de compás puede mezclar filas viejas y nuevas durante un paso, y eso
  es aceptable (FR-935: «se oye en la siguiente pasada»).
- **Alternativas**: cola de ediciones (más código, mismo resultado). Doble búfer con puntero atómico
  (necesita `unsafe` o `Arc` en el hilo de audio).

## R7. Síntesis de cada instrumento

| Instrumento | Receta | Bloques reutilizados |
|-------------|--------|----------------------|
| KICK | seno; frecuencia `tune · 2^(punch · 4 · e_p)` con `e_p` exponencial de 30 ms; amplitud exponencial (DECAY); DRIVE = `soft_saturate` con ganancia 1–8 | `phase`, `filter::soft_saturate` |
| SNARE | dos senos (`tune`, `tune · 1.62`) con caída corta, más ruido por SVF paso alto (TONE → 1–12 kHz); SNAPPY mezcla las dos partes | `Noise`, `Svf` |
| CLAP | ruido → SVF paso banda (TONE); envolvente de 4 ráfagas separadas SPREAD ms y una cola (DECAY) | `Noise`, `Svf` |
| CLOSED/OPEN HAT | 6 cuadradas a razones metálicas fijas (`tune` ± st) + ruido → SVF paso alto (TONE); caída exponencial; choke del abierto con fundido de 3 ms | `phase`, `Noise`, `Svf` |
| LOW/HIGH TOM | seno con barrido de 1 octava a `tune` en 20 ms; caída exponencial | `phase` |
| RIM SHOT | seno a `tune` de 5 ms + ráfaga de ruido de 2 ms por SVF paso banda (TONE) | `phase`, `Noise`, `Svf` |

- Las caídas son exponenciales con un coeficiente por muestra que se calcula al disparar, sin `powf` por
  muestra. Re-disparar o hacer choke usa un declick lineal de 3 ms (`DRUM_DECLICK_MS`).
- La semilla del ruido es fija por pista en el render (determinismo, SC-903) y viene de `live_seed()` en
  vivo.
- **Alternativas**: modelos físicos o FM. Son más caros y no aportan a la v1 (YAGNI).

## R8. Velocidad, acento y límite de salida

- **Decisión**:
  - ganancia de velocidad = `10^((v/127 − 1) · 36 / 20)` (rango de 36 dB, monótona);
  - los pasos disparan con `v = 100`, y un acento multiplica por `1 + ACCENT` (hasta +6 dB);
  - la salida pasa por `shaper::soft_knee` como limitador final, determinista y sin anticipación.
- **Por qué**: SC-907 (pico monótono, nunca fuera de rango). La curva en dB es la que se percibe natural.
- **Alternativas**: ganancia lineal `v/127` (las velocidades bajas suenan demasiado flojas). Limitador con
  anticipación (latencia, que habría que comunicar al anfitrión).

## R9. Formato de preset de kit

- **Decisión**: `{"format":"sinte-drums-kit","version":1,"name":…,"params":{…},"patterns":[…16 × 8 cadenas…]}`.
  Cada fila es una cadena de 16 caracteres `.` / `x` / `X` (apagado, normal, acento): es legible y fácil de
  editar a mano. Mismo límite de 64 KiB y misma validación que los presets de Sinte. Se guarda en
  `<dir de presets>/drums/`.
- **Por qué**: FR-940 y FR-941. La subcarpeta evita que cada producto liste los archivos del otro, y el
  campo `format` distinto hace que cada uno rechace los del otro.
- **Alternativas**: arrays de enteros (se leen peor). Un solo archivo con todos los kits (un error de
  escritura los pierde todos).

## R10. Teclado del ordenador

- **Decisión**: `A S D F G H J K` = KICK, SNARE, CLAP, CLOSED HAT, OPEN HAT, LOW TOM, HIGH TOM y RIM SHOT;
  `espacio` = PLAY/STOP. Usa teclas físicas, como Sinte.
- **Por qué**: la fila central, la misma convención que Sinte (FR-922).

## Dependencias nuevas

En el producto, ninguna. Todo usa las del workspace (`rtrb`, `serde_json`, `clack-*`, `egui`, `hound`,
`clap`). `cargo-deny` no cambia.

Solo para tests (T077): **`allocation-counter` 0.8.1**, en `[dev-dependencies]` de `sinte-core` y
`sinte-plugin`.

- **Por qué**: el Principio I prohíbe reservar o liberar memoria en el hilo de audio, y contarlo exige un
  asignador global propio, es decir, `unsafe`, que el Principio III prohíbe en nuestros crates. Este crate
  lo encapsula: aquí solo se llama a `measure`, una función segura. Cuenta por hilo, así que los tests en
  paralelo no se mezclan. `MIT/Apache-2.0`, sin dependencias, y no llega a ningún binario publicado.
- **Límites**: sustituye el asignador de todo el binario de test, por eso cada test de reservas va en su
  propio archivo de `tests/`. No detecta locks ni E/S.
- **Alternativas**: un `GlobalAlloc` propio (exige `unsafe` y enmendar la constitución);
  `assert_no_alloc` (aborta el proceso en vez de dar un recuento que se pueda comprobar con `assert_eq!`).

## Medición de rendimiento (T076, SC-904)

`cargo bench -p sinte-core --bench drums`, 48 kHz, bloque de 512 frames, peor caso (las 8 pistas
con acento en las 16 semicorcheas a 300 BPM y DECAY al máximo) frente a Sinte con 8 voces:

| Versión | Caja | Sinte (8 voces) |
|---------|------|-----------------|
| Primera implementación | 199 µs | 144 µs |
| Panorama cacheado e incrementos de fase precalculados | 159 µs | 151 µs |
| Barridos con `phase::scale_increment` | 147 µs | 142 µs |
| Seno parabólico (`voices::fast_sin`, error < 0,002) | **140 µs** | **148 µs** |

Resultado: la caja cuesta menos que Sinte con 8 voces, aunque con poco margen (~5 %, dentro del
ruido entre ejecuciones). Las optimizaciones no cambian el comportamiento comprobado por los tests;
`fast_sin` cambia el timbre de forma inaudible.
