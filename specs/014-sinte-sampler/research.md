# Research: Sampler «Sinte Sampler» (014)

Cada decisión: **Decisión** · **Por qué** · **Alternativas descartadas**.

## R1. Dónde vive el código (sin crates nuevos)

- **Decisión**: el DSP va en `sinte_core::sampler`; la lectura del WAV, la carga y el formato de preset
  en `sinte_preset::sampler`; el panel en `sinte_gui::sampler`. El binario `sinte-sampler` es un tercer
  `[[bin]]` de `sinte-app`, y el plugin «Sinte Sampler» es una tercera clase de `sinte-plugin`.
- **Por qué**: es el mismo patrón que la spec 009 (R1) y no exige enmiendas. El Principio V prohíbe la
  E/S en `sinte-core`, y `sinte-preset` ya es el crate de archivos que usan la app, la GUI y el plugin
  (el plugin no puede depender de `sinte-audio` ni de `sinte-app`). El DSP queda dentro del gate de
  cobertura de `sinte-core`.
- **Alternativas**: un crate `sinte-sample` para la E/S de audio. Aísla mejor `hound`, pero añade una
  capa nueva al Principio V (enmienda) para unas 600 líneas.

## R2. Representación del sample en memoria

- **Decisión**: `SampleBuffer` inmutable con `data: Box<[f32]>` entrelazado (1 o 2 canales),
  `channels`, `sample_rate_hz` y `frames`. Se construye una vez, fuera del hilo de audio, y se comparte
  como `Arc<SampleBuffer>`. Los samples mono no se duplican a estéreo. El límite es
  `MAX_SAMPLE_FRAMES = 60 s × 192 kHz = 11 520 000`.
- **Por qué**: `f32` es el formato de las muestras (Principio II) y evita convertir en cada lectura.
  Mantener mono en un canal reduce a la mitad la memoria del caso más común. `Arc` permite que la GUI
  (vista de la onda), el lado no-RT y el motor compartan los datos sin copias.
- **Alternativas**:
  - Guardar el formato original (`i16`, `i24`) y convertir al leer: ahorra memoria, pero añade una
    rama por formato en el bucle RT.
  - Remuestrear al cargar a la frecuencia del dispositivo: exige un remuestreador de calidad (fuera de
    alcance) y volver a cargar si el DAW cambia de frecuencia.

## R3. Lectura y validación del WAV

- **Decisión**: `hound` 3.5 (ya en el workspace, en `sinte-app`) pasa a ser dependencia de
  `sinte-preset`. Orden de validación en `sinte_preset::sampler::wav::read`:
  1. abrir el archivo y leer el tamaño del **descriptor abierto** (sin carrera comprobar/usar, como en
     `library::load_path`); más de `MAX_SAMPLE_FILE_BYTES` (64 MiB) o no es un archivo ⇒ rechazo;
  2. leer la cabecera con `hound::WavReader` sobre un `Read` acotado (`take`) a ese tamaño;
  3. comprobar formato (PCM entero de 16, 24 o 32 bits, o coma flotante de 32 bits), canales (1 o 2) y
     frecuencia (8–192 kHz);
  4. comprobar `duration()` declarada: 0 frames ⇒ `Empty`; que los datos declarados quepan en lo
     que queda del archivo tras la cabecera ⇒ si no, `Truncated` antes de reservar; más de 60 s ⇒
     `TooLong` (una cabecera que miente sobre su tamaño es un archivo truncado, no uno largo);
  5. reservar `frames × canales` (ya acotado) y leer muestra a muestra, convirtiendo a `f32`; un error
     de lectura o un valor no finito ⇒ rechazo.
- **Por qué**: `hound` lleva años en el árbol de dependencias, tiene licencia Apache-2.0 y no usa
  `unsafe` en la lectura. Los pasos 1–4 impiden que una cabecera falsa provoque una reserva grande
  (FR-1412, FR-1413). Toda la validación es una función pura sobre un `Read`, así que se prueba con un
  corpus de archivos y con proptest de bytes aleatorios (sin panics).
- **Ajustes de la implementación (fase 4)**: `hound` informa del fin de archivo como un error de
  E/S genérico, así que un error de E/S sobre un archivo abierto es `Truncated`, y un archivo de
  menos de 12 bytes es `NotWav`. Algunos WAV válidos que no se admiten (ADPCM de 4 bits, float de
  64 bits) fallan en `hound` con un error de formato genérico: el lector guarda los primeros
  64 bytes de la cabecera y, si el código de formato no es PCM, float o `EXTENSIBLE`, responde
  `Unsupported`. La reserva acotada se prueba contando bytes leídos, no reservas: un contador de
  reservas necesita un `GlobalAlloc` con `unsafe`, que el Principio III prohíbe.
- **Alternativas**:
  - `symphonia`: decodifica muchos formatos que la spec excluye; es mucho más grande.
  - Un lector WAV propio: menos dependencias, pero más superficie de ataque escrita a mano y sin el
    historial de pruebas de `hound`.

## R4. Entregar y liberar el sample sin tocar el hilo de audio

- **Decisión**:
  - El lado no-RT envía `SampleSwap { buffer: Option<Arc<SampleBuffer>>, id: u64 }` por una cola `rtrb`
    de capacidad 4 (`None` = descargar el sample).
  - Al aplicar un swap, el motor mueve el sample actual a `previous` y funde las voces que lo usan
    (R7). Cuando ninguna voz lo usa, lo empuja a la cola de retiro (`rtrb`, capacidad 4, motor →
    lado no-RT).
  - El motor **solo saca un swap de la cola si la cola de retiro tiene hueco** y no hay ya un
    `previous`. Así nunca tiene que soltar un `Arc` en el hilo de audio. Si hay cargas muy seguidas,
    esperan en la cola (gana la última; las intermedias vuelven por la cola de retiro).
  - El motor publica en un atómico (`SamplerShared::active_sample_id`) el `id` del sample que suena;
    la GUI y las pruebas lo usan para saber que el swap se aplicó.
  - `SampleLoader` (en `sinte-preset`) es el único productor de swaps. Tiene un hilo `sample-loader`
    para las cargas desde la GUI (no bloquean el repintado) y una carga síncrona (`load_now`) para el
    render, `state.load` del plugin y la apertura de proyectos. El mismo hilo vacía la cola de retiro
    cada `SAMPLE_RETIRE_POLL_MS` = 100 ms y en cada carga.
- **Por qué**: Principio I. Mover un `Arc` por `rtrb` no reserva memoria, y el último `drop` (que libera
  hasta 88 MiB) ocurre siempre en el hilo `sample-loader`. La carga síncrona en `state.load` garantiza
  que un bounce del DAW justo después de abrir el proyecto ya suene con el sample. CLAP permite bloquear
  el hilo principal y la carga está acotada por SC-1404 (< 1 s).
- **Alternativas**:
  - `arc-swap` / `basedrop`: dependencias nuevas para lo que dos colas `rtrb` ya resuelven.
  - Que el lado no-RT guarde siempre una copia del `Arc` para que el motor nunca suelte la última: no se
    cumple al encadenar cargas, porque el lado no-RT sustituye su copia antes de que el motor termine
    el fundido.

## R5. Posición e incremento en el sample

- **Decisión**: la posición es un `u64` en punto fijo **Q32.32** (`SamplePos`): 32 bits de frame
  entero (hasta 4,29 × 10⁹ frames, muy por encima de `MAX_SAMPLE_FRAMES`) y 32 bits de fracción. El
  incremento por frame de salida se calcula en `f64`:
  `ratio = 2^((nota − ROOT + TRANSPOSE)/12 + FINE/1200) · sr_sample / sr_salida`, saturado a
  `[MIN_PLAYBACK_RATIO, MAX_PLAYBACK_RATIO] = [2⁻¹⁰, 2⁶]`, y se convierte a Q32.32 en una única
  función auditada, `phase::sample_increment`. `SamplePos::fraction()` (a `f32`) y
  `phase::fraction_to_frame` (porcentaje → frame) son los otros dos casts.
- **Por qué**:
  - Es exacto y determinista: avanzar es una suma entera, sin deriva por redondeo de coma flotante
    (SC-1407).
  - Un `f64` acumulado pierde resolución fraccionaria al crecer el índice; Q32.32 la mantiene
    constante (2⁻³² frame).
  - La saturación evita incrementos de 0 y lecturas absurdas con notas muy lejos de la raíz, y deja
    margen para SC-1401 (±1 octava).
  - Poner los casts en `phase.rs` respeta la regla de `CLAUDE.md` («casts solo en
    `phase.rs`/`param_store.rs`») sin enmienda.
- **Alternativas**:
  - `f64` acumulado: más simple, pero la precisión de la fracción depende de la posición.
  - Reutilizar la fase Q0.32: da la vuelta en cada ciclo; no representa una posición en un sample.

## R6. Loop y crossfade

- **Decisión**: con MODE = LOOP, la posición avanza desde START. Al llegar a LOOP END se resta
  `loop_len = LOOP END − LOOP START` (conservando la fracción). En los últimos `xf` frames antes de
  LOOP END, la salida es `(1 − t)·s(pos) + t·s(pos − loop_len)`, con `t` lineal de 0 a 1. Así el final
  del tramo se mezcla con lo que hay justo antes de LOOP START, y el salto cae en un punto donde las dos
  señales ya coinciden. `xf = min(CROSSFADE · loop_len, loop_len / 2, LOOP START − START)`.
- **Por qué**: es el crossfade de loop clásico de los samplers. Solo necesita datos que ya están en
  memoria y no altera el sample. Con un fundido lineal, dos fragmentos correlacionados (el caso típico
  de un loop) mantienen el nivel.
- **Alternativas**:
  - Crossfade de potencia constante (seno/coseno): mejor para material no correlacionado, peor para
    loops cortos tonales; queda como mejora si un test de SC-1405 lo pide.
  - Precalcular un sample con el loop ya fundido: rápido en RT, pero exige reprocesar al mover las
    marcas y duplica memoria.
- **Consecuencia documentada**: si LOOP START = START, `xf = 0` y el salto puede oírse. El panel lo
  indica con el valor efectivo del crossfade.
- **Marcas movidas mientras suena (fase 6)**: la región se recalcula en cada vuelta. Si la posición
  tras la vuelta ya no cae dentro del loop nuevo (antes de su crossfade), el lector salta a LOOP START
  y funde la lectura anterior en `SAMPLER_DECLICK_MS` (fundido cruzado dentro del propio lector, como
  la cola de research R7). Lo comprueba `sampler_loop.rs` (e).

## R7. Declick: voz con lector de cola

- **Decisión**: cada voz tiene un lector principal y un lector de cola opcional. Al re-disparar la
  misma nota, al robar la voz o al sustituir el sample, el lector principal pasa a ser la cola y se
  funde a 0 en `SAMPLER_DECLICK_MS` = 3 ms, mientras el lector nuevo empieza sin retraso. En ONE-SHOT,
  el lector principal empieza a fundirse 3 ms (en frames de salida) antes de llegar a END. Cada lector
  sabe si lee el sample actual o el anterior (`SampleSlot::Current | Previous`), sin guardar `Arc`.
- **Por qué**: sin retraso en el ataque (tocar rápido sigue siendo preciso) y sin chasquidos. Es el
  mismo valor de 3 ms que la caja de ritmos (`DRUM_DECLICK_MS`). Los lectores no guardan `Arc`, así que
  una voz nunca suelta una referencia en el hilo de audio.
- **Alternativas**:
  - Fundir y luego empezar (como un stop-start): añade 3 ms de latencia al re-disparo.
  - Cortar sin fundido: chasquido audible (incumple FR-1415 y FR-1440).

## R8. Diálogo de archivo y arrastrar y soltar

- **Decisión**:
  - **Diálogo**: dependencia nueva `rfd` 0.18 (MIT) en `sinte-gui`, con sus features por defecto: en
    Linux, el portal XDG por D-Bus, sin necesidad de GTK al compilar. `rfd::FileDialog::new()
    .add_filter("WAV", &["wav", "WAV"]).pick_file()` se llama de forma modal en el hilo de la GUI (en
    el plugin, el hilo principal del anfitrión; macOS lo exige). El audio no se ve afectado, porque va
    en su propio hilo. Si el diálogo no se puede abrir (sin portal, sin D-Bus), el panel muestra un
    error en español y el log registra `sample_dialog_failed`.
  - **Arrastrar y soltar**: en la app, `egui` entrega los archivos en `RawInput::dropped_files`. En el
    plugin, `egui-baseview` 0.9 no reenvía los eventos de soltar archivos de `baseview`, así que en esta
    spec el plugin carga solo con LOAD.
- **Por qué**: `rfd` es la biblioteca de diálogos nativos más usada con `egui`, sin `unsafe` en nuestro
  código y con licencia permitida por `deny.toml`. Implementar los tres diálogos nativos a mano exigiría
  `unsafe` (prohibido).
- **Pendiente (T001, spike)**: comprobar en Linux, Windows y macOS, en la app y dentro de un anfitrión,
  que el diálogo abre y devuelve una ruta. Pasar `cargo deny check` y `cargo audit` con el árbol nuevo.
- **Verificación (T001)**: `rfd` 0.18 añadido al workspace y a `sinte-gui`. En Linux, `cargo build
  -p sinte-gui` compila sin GTK. `cargo deny check` da `advisories ok, bans ok, licenses ok, sources ok`
  (solo los avisos de duplicados que ya existían). `cargo audit --deny warnings` no encuentra
  vulnerabilidades. **Pendiente de prueba manual** (el entorno de CI no tiene pantalla ni portal
  XDG): abrir el diálogo en Linux, Windows y macOS, en la app y en el editor del plugin dentro de un
  anfitrión. Se hace en T075 (quickstart). Si falla allí, se aplica el plan B.
- **Plan B (si T001 falla)**: sin `rfd`. La app carga solo por arrastrar y soltar y el plugin con un
  campo de texto para la ruta. Exige actualizar FR-1417 y FR-1454 y avisar al usuario.
- **Nota sobre la spec**: FR-1454 pide arrastrar y soltar en el plugin «cuando el anfitrión lo
  permite». La limitación aquí es de `egui-baseview`, no del anfitrión, así que FR-1454 se actualizó al
  hacer este plan: en el plugin, solo LOAD.
- **Alternativas**:
  - Un navegador de archivos propio dentro del panel: no necesita dependencias, pero es mucho trabajo
    de GUI y no es lo que el usuario espera.
  - `native-dialog`: menos mantenido.
  - `rfd` con GTK3: añade `libgtk-3-dev` como requisito de compilación en Linux.

## R9. Referencia al sample en presets, estado y proyectos

- **Decisión**: el campo `sample` del preset es `null`, `{"path": "<ruta absoluta>"}` o
  `{"factory": "<id>"}`. La ruta se guarda absoluta y en UTF-8, con un máximo de 4096 bytes; una ruta
  no representable en UTF-8 no se puede guardar y el panel lo indica. El estado del plugin y las pistas
  SAMPLER del Studio guardan el preset completo, es decir, la ruta y nunca el audio (Q1). Al restaurar,
  la ruta pasa por la misma validación que una carga manual. Si falta o no es válida, se aplican los
  demás valores, el instrumento queda en silencio y el panel muestra el nombre del archivo que falta
  (FR-1463).
- **Por qué**: Q1. El estado cabe en 64 KiB y el proyecto del Studio en su límite de 4 MiB.
- **Alternativas**: rutas relativas al preset o al proyecto. Son útiles para mover proyectos entre
  equipos, pero quedan fuera de alcance; se pueden añadir sin romper el formato (campo nuevo).

## R10. Samples y presets de fábrica

- **Decisión**: cuatro WAV propios (mono, 48 kHz, 16 bits, ≤ 3 s cada uno, ≤ 1 MiB en total) generados
  con `sinte render` a partir de presets de fábrica de Sinte, versionados en `assets/samples/` e
  incrustados en `sinte-preset` con `include_bytes!`. Se decodifican con la misma función `wav::read`
  que los archivos del usuario (y su test lo comprueba). Presets de fábrica: `Init` (sample `sine`,
  ONE-SHOT), `Pluck` (`pluck`, ONE-SHOT), `Warm Pad` (`pad`, LOOP con crossfade) y `Sub Bass`
  (`bass`, LOOP).
- **Por qué**: «suenan sin descargar nada» (Historia 8) y sin licencias de terceros (supuesto de la
  spec). Incrustarlos evita depender de rutas de instalación distintas en cada sistema y en cada DAW.
- **Alternativas**: instalar los WAV junto al binario o al plugin. Exige localizar la carpeta en tiempo
  de ejecución en tres sistemas y dentro de bundles CLAP/VST3.

## R11. Asignación de voces compartida

- **Decisión**: la regla de `Engine::voice_for` (la que ya suena con esa nota → una libre → la liberada
  más antigua → la más antigua) pasa a `sinte_core::voice_alloc::pick`, genérica sobre un trait pequeño
  `VoiceSlot` (`is_idle`, `is_held`, `note`, `age`). La usan `Engine` y `Sampler`.
- **Por qué**: DRY con dos usuarios reales (Principio VIII). FR-1440 y FR-1441 piden exactamente la
  misma regla que Sinte. Las pruebas existentes de Sinte son la red del refactor.
- **Alternativas**: copiar la función en el sampler. Funciona igual, pero dos copias acaban
  divergiendo.

## R12. Curva de velocidad

- **Decisión**: `gain = 10^((v/127 − 1) · VELOCITY · SAMPLER_VELOCITY_RANGE_DB / 20)`, con
  `SAMPLER_VELOCITY_RANGE_DB = 36` y `VELOCITY` en `0..=1`.
- **Por qué**: es la misma curva que la caja de ritmos (spec 009, R8), escalada por VELOCITY. Con
  VELOCITY = 0, la ganancia es 1 para cualquier velocidad (FR-1442). Es monótona en `v` (SC-907 /
  Historia 5).
- **Alternativas**: una curva lineal en amplitud: se oye mal en el extremo bajo.

## R13. Notas de implementación (Fases 10 y 11)

- **Código del tipo de pista**: `TrackKind::Sampler` usa `code() = 3`, no 2 como decía T066: el 2
  ya era `Drums` en la spec 013. El JSON usa la clave `"sampler"`, así que el código no se guarda.
- **Automatización**: se añade el destino `AutoTarget::Sampler(SamplerParamId)` (prefijo
  `sampler:`) para que las pistas SAMPLER se automaticen igual que las SINTE.
- **Transporte del Studio**: los botones se reordenan en `layout/studio.rs` para que quepa
  «+ SAMPLER» entre «+ DRUMS» y «- TRACK».
- **Plugin**: al activar, el motor recibe el sample actual con `set_sample_immediate` y el cargador
  se conecta con `attach_synced`, que no vuelve a enviar ese sample. Reenviarlo era un swap y
  fundía a silencio las notas del primer bloque.
- **Sin contador de reservas en el test del plugin**: un `GlobalAlloc` de prueba exige `unsafe`, que
  `sinte-plugin` no permite. Lo cubren las pruebas de `sinte-core` (sin reservas en `render`).

## R14. Resultados del benchmark (T069, SC-1408 y SC-1404)

Medido con `cargo bench` (criterion) en el contenedor de CI de desarrollo, a 48 kHz:

| Benchmark | Tiempo (mediana) |
|-----------|------------------|
| `sampler/sampler_render_512_poly8_60s` (8 voces en LOOP sobre 60 s estéreo) | 4,9 µs |
| `sampler/sinte_render_512_poly8` (referencia: Sinte, 8 voces, sierra) | 169 µs |
| `sample_load/read_wav_60s_stereo_48k_i16` (11 MB) | 50 ms |
| `sample_load/read_wav_60s_stereo_48k_f32` (23 MB) | 96 ms |

- **SC-1408**: el sampler cuesta unas 35 veces menos que Sinte con las mismas voces. Se comprobó
  aparte que las 8 voces suenan durante la medida (pico 1,0 y 8 voces activas).
- **SC-1404**: la carga del WAV más grande admitido a 48 kHz tarda menos de 0,1 s (objetivo: 1 s).
- **Desviación**: la medida de `read_wav` está en `crates/sinte-preset/benches/sample_load.rs`, no
  en `sinte-core/benches/sampler.rs`, porque `sinte-core` no hace E/S ni conoce el formato WAV. Se
  añade `criterion` (ya dependencia del workspace) como dev-dependency de `sinte-preset`.
