# Research: Voz cantada «Sinte Voz» (022)

Fase 0 del plan. Cada decisión tiene su motivo y las alternativas que se descartaron. Ninguna
`NEEDS CLARIFICATION` queda abierta.

## R1. Dónde vive el código

- **Decisión**: módulos nuevos en los crates que ya existen, sin crates nuevos (como las specs 009 y
  014). DSP y texto en `sinte_core::singer`, formatos en `sinte_preset::singer`, panel en
  `sinte_gui::singer`, binario `sinte-voz` en `sinte-app` y herramientas en `sinte-mcp`.
- **Motivo**: el análisis de la letra es dominio puro (texto → sílabas → fonemas), sin E/S. Por eso
  va en `sinte-core`, dentro del gate de cobertura. El código usa `singer` porque los identificadores
  van en inglés y `voice` ya nombra a las voces de Sinte Osc (`voice.rs`, `voice_alloc.rs`). El
  producto y el binario siguen llamándose «Sinte Voz» / `sinte-voz`, y la clave del tipo de pista en
  los archivos es `"voz"`.
- **Alternativas**: un crate `sinte-voz` aparte. Se descarta porque duplicaría la raíz de
  composición y tendría que depender de `sinte-core` igual. Una nueva raíz de composición necesita
  una enmienda y no aporta nada.

## R2. Dos mitades: articulación y motor de sonido (preparado para la spec 023)

- **Decisión**: el canto se parte en dos capas con un contrato pequeño entre ellas.
  1. **Articulación** (`singer::articulator`): recibe sílabas, notas y tiempos. Decide qué fonema
     suena en cada momento, la altura (portamento y vibrato) y la intensidad. Produce un
     `VoiceFrame` cada `SINGER_CONTROL_FRAMES` (32) frames.
  2. **Motor** (`trait VoiceBackend`): convierte cada `VoiceFrame` en audio mono. En esta spec hay
     un solo motor, `FormantBackend`.

  El instrumento es genérico: `Singer<B: VoiceBackend = FormantBackend>`. El despacho es estático,
  sin `dyn` ni `Box` en el audio.
- **Motivo**: el usuario quiere tener los dos motores a la vez más adelante (formantes y banco de voz
  grabado, spec 023), con la misma letra, el mismo Studio y el mismo MCP. Con esta separación, la
  023 agrega un segundo `VoiceBackend` y un parámetro ENGINE, y no toca el silabeo, los tiempos ni
  los formatos. Además, la articulación se puede probar sin generar audio (Principio IV). El trait
  cuesta muy poco y sigue la letra O del Principio V. No es una abstracción sin uso: la articulación
  y el motor se prueban por separado desde la primera tarea.
- **Alternativas**: un único motor monolítico. Se descarta porque la 023 tendría que reescribir la
  articulación o duplicarla. `Box<dyn VoiceBackend>` se descarta porque el Principio I y el plan 014
  evitan `dyn` en el audio, y un `enum` de motores basta cuando haya dos.

## R3. Fuente glotal

- **Decisión**: modelo polinómico **KLGLOTT88** (Klatt & Klatt, 1990). La derivada del flujo glotal
  durante la fase abierta es `a·t − b·t²`. En la fase cerrada vale 0. El cociente de apertura OQ va
  de `GLOTTAL_OQ_TENSE` (0,40) a `GLOTTAL_OQ_LAX` (0,80) según TENSION. Le sigue una inclinación
  espectral (TL) de un polo, más cerrada cuanto menos TENSION. La fase usa el acumulador Q0.32 de
  `phase.rs`, así que la afinación tiene la misma precisión que el oscilador de Sinte (SC-2201).
  El salto al cierre de la glotis se suaviza con `poly_blep` (`polyblep.rs`). Sin eso, las notas
  agudas producen aliasing.
- **Aire**: ruido de `noise.rs` (con semilla). Se modula por la fase abierta del pulso, porque el
  aire pasa con la glotis abierta. Lo mezcla BREATH. Con BREATH al 100 % la sonoridad es 0 y se
  obtiene un susurro (preset «Susurro»).
- **Jitter y shimmer**: en cada periodo glotal se perturban un poco el periodo
  (`GLOTTAL_JITTER_RATIO` = 0,4 %) y la amplitud (`GLOTTAL_SHIMMER_DB` = 0,3 dB). Los valores salen
  del mismo `Noise` con semilla, así que el render sigue siendo determinista (SC-2205).
- **Motivo**: KLGLOTT88 tiene forma cerrada (no hace falta resolver ecuaciones en cada periodo,
  como en LF). Se controla con un solo número perceptual (OQ) y es la fuente del sintetizador de
  Klatt, para el que existen tablas de consonantes publicadas.
- **Alternativas**: LF (Fant, Liljencrants y Lin, 1985). Es más realista, pero exige resolver de
  forma iterativa un parámetro en cada periodo o tabularlo; puede llegar en una spec de calidad
  posterior. Rosenberg es más simple, pero no separa la apertura de la inclinación espectral. Un
  tren de impulsos filtrado suena áspero y metálico.

## R4. Tracto vocal

- **Decisión**: Klatt híbrido (cascada y paralelo).
  - **Rama sonora**: `FORMANT_COUNT` = 5 resonadores en **cascada**. Cada uno es un `Svf` de
    `filter.rs` usado como paso bajo con `q = F / BW`. El paso bajo de 2 polos tiene ganancia 1 en
    continua y un pico en `F`. Así, la cascada da las amplitudes relativas de los formantes sin
    ajustarlas a mano.
  - **Rama de fricación**: ruido → 2 `Svf` paso banda (resonancias de la fricativa) + un paso alto
    directo para /s/ y /f/. Las explosiones de las oclusivas usan esta misma rama.
  - **Nasales**: un murmullo nasal (F1 bajo de unos 250 Hz, anchos de banda grandes y amplitud
    reducida), sin antiformantes. Es una limitación conocida que queda documentada.
  - Las frecuencias y los anchos de banda se interpolan una vez por `VoiceFrame`. Además se
    suavizan con `Smoother` muestra a muestra, para que no haya clics (FR-2209).
- **Motivo**: el `Svf` TPT de Sinte ya está probado y es estable aunque el corte se module muestra a
  muestra (spec 002). Reutilizarlo evita un resonador nuevo con sus propios casts (Principio II). La
  cascada es la forma estándar para las vocales; el paralelo es la forma estándar para el ruido.
- **Alternativas**: el resonador de diferencias de Klatt (`y = A·x + B·y₁ + C·y₂`). Es equivalente,
  pero sería otro filtro con otra conversión `f64 → f32` y menos estable al modularlo. Un banco
  totalmente paralelo exige ganancias por formante y fonema, y es más fácil equivocarse.
  Antiformantes nasales con un cero: quedan para una spec de calidad.

## R5. Tabla de formantes del español

- **Decisión**: el timbre base es de **hombre adulto**. Los valores de F1–F3 de las vocales salen de
  Aronson y Furmanski (2000), *Características acústicas de las vocales del español rioplatense*,
  tabla I (columna de hombres):

  | Vocal | F1 | F2 | F3 |
  |-------|----|----|----|
  | /i/ | 290 | 2295 | 2915 |
  | /e/ | 430 | 2120 | 2628 |
  | /a/ | 830 | 1350 | 2450 |
  | /o/ | 510 | 860 | 2480 |
  | /u/ | 335 | 720 | 2380 |

  F4 = 3300 Hz y F5 = 3750 Hz, con anchos de banda B1–B5 = 60, 90, 150, 200 y 200 Hz, salen de los
  valores por defecto de Klatt (1980). Las semivocales /j w/ son /i u/ con duración corta. Los
  objetivos de las consonantes (*loci* de F2, frecuencias de la fricación, duraciones) se adaptan de
  la tabla de Klatt (1980) y se ajustan con las pruebas de escucha de `quickstart.md`.
- Las voces más agudas (Soprano) salen de FORMANT positivo. Este control escala todos los formantes
  por igual, sin tocar la afinación (Historia 3).
- **Motivo**: es un estudio publicado, del dialecto del usuario y con F3, que hace falta para la
  cascada. SC-2202 mide F1 y F2 contra esta tabla.
- **Riesgo**: la columna de F1 de mujeres del mismo estudio no se pudo verificar (la extracción del
  PDF parece desalineada). Por eso solo se usan los valores de hombres, y las voces femeninas se
  logran con FORMANT.
- **Alternativas**: Quilis y Esgueva (1983) o Martínez Celdrán (1995), con valores del español
  peninsular. Pueden sumarse como segunda tabla si se agrega un DIALECT peninsular (fuera de
  alcance).

## R6. De la letra a los fonemas

- **Decisión**: una tubería de funciones puras en `singer::lyric`, `singer::syllable` y
  `singer::g2p`:
  1. **Normalización**: minúsculas (`char::to_lowercase`). Las secuencias descompuestas más comunes
     (vocal + U+0301, u + U+0308, n + U+0303) se convierten a mano en la letra compuesta, sin
     dependencias nuevas. Los caracteres no admitidos se descartan y se informan con su posición
     (FR-2220).
  2. **Tokens**: palabras, `-` (melisma), `_` (sinalefa) y `/` (corte manual) (FR-2201).
  3. **Silabeo** por reglas (FR-2202): una consonante entre vocales va con la vocal siguiente; los
     grupos inseparables y los dígrafos no se parten; *i/u* átonas junto a otra vocal forman
     diptongo, y con tilde forman hiato; dos vocales abiertas forman hiato. La *h* muda no impide el
     diptongo.
  4. **G2P** con reglas ordenadas por contexto (FR-2203). Los alófonos [β ð ɣ] aparecen tras vocal
     o consonante no nasal; [ŋ] antes de /k g/. La «r» es múltiple a principio de palabra y tras
     *l, n, s*. «x» = /ks/, y una lista corta de excepciones (`méxico`, `oaxaca`, `texas`, `xavier`)
     usa /x/.
  5. **Yeísmo diferido**: *ll* e *y* consonántica dan el fonema `Phone::Yeismo`. El articulador lo
     realiza como [ʝ] (NEUTRO) o [ʒ] (RIOPLATENSE, por defecto) según DIALECT **en el momento de cantar**. Cambiar DIALECT no obliga a
     volver a analizar la letra ni a recompilar la canción del Studio.
- **Motivo**: el español tiene una ortografía casi fonética, así que las reglas cubren casi todo sin
  diccionario. Las funciones puras se prueban con la tabla de SC-2203.
- **Alternativas**: un diccionario de pronunciación es grande, tiene licencia y no aporta en
  español. `unicode-normalization` sería una dependencia nueva para pocos casos.

## R7. Tiempos de los fonemas

- **Decisión**: cada fonema tiene una duración nominal en ms (tabla del `data-model.md`). Para cada
  sílaba:
  - **Ataque**: las consonantes de ataque se colocan antes del inicio de la nota. Su suma está
    limitada a `MAX_ONSET_LEAD_MS` (250 ms) y al silencio o al final de la nota anterior, dejando a
    esa nota al menos `MIN_VOWEL_MS` (30 ms) de vocal. Si no caben, se comprimen en proporción
    (Edge Cases).
  - **Núcleo**: la vocal (con sus semivocales) empieza **exactamente** en el inicio de la nota
    (FR-2210). Las semivocales duran `GLIDE_MS` (40 ms) dentro del núcleo.
  - **Coda**: las consonantes de coda terminan en el final de la nota.
  - **Transiciones** entre fonemas: `TRANSITION_MS` por pares de clases (vocal–vocal 60 ms,
    consonante–vocal 40 ms, etc.).
  - **Melisma** (`-`): la nota solo cambia la altura; la vocal sigue y no se articula nada.
- **Motivo**: la percepción del ritmo en el canto se apoya en el inicio de la vocal. Así lo hacen
  Vocaloid y UTAU, con el *preutterance* o la *overlap*.

## R8. Ver el futuro: notas conocidas de antemano

- **Decisión**: `Singer` tiene, además de `Instrument::handle_event`, un método
  `schedule(note: SungNote, due_in: u32)`. Agenda una nota con su sílaba para dentro de `due_in`
  frames, en una cola de capacidad fija `SINGER_SCHEDULE_CAPACITY` (16).
  - **Studio y render**: al comienzo de cada bloque, el motor del estudio busca en las pistas VOZ
    los eventos que caen dentro de `SINGER_LOOKAHEAD_MS` (500 ms), según el tempo actual, y los
    agenda con su distancia exacta en frames. Como `500 > MAX_ONSET_LEAD_MS (250) + bloque máximo`,
    cada nota se agenda antes de que haga falta empezar su consonante. El resultado no depende del
    tamaño de bloque (SC-2205). Al saltar el cursor, al hacer loop o al parar, la cola se vacía.
  - **En vivo** (`handle_event`): la nota llega con `due_in = 0`. El ataque se comprime a
    `LIVE_ONSET_MAX_MS` (40 ms) después de pulsar, y después llega la vocal (Edge Cases).
- **Motivo**: con el tempo en ms, convertir el adelanto de la consonante a ticks al compilar la
  canción fallaría si el tempo cambia durante la reproducción. La ventana en frames funciona con
  cualquier tempo.
- **Alternativas**: retrasar toda la pista VOZ una latencia fija. Habría que compensarla en la
  mezcla y en el metrónomo, y la latencia también se notaría en vivo.

## R9. La letra en el Studio y en vivo

- **Decisión**:
  - `Clip` gana `lyric: Option<Lyric>` (`Lyric` es un `String` validado de hasta `MAX_LYRIC_CHARS`).
    Duplicar, mover, deshacer y rehacer copian el clip con su letra, sin código nuevo en
    `history.rs`.
  - Al compilar la `Song` (fuera del audio), las sílabas de cada clip VOZ se reparten sobre sus
    notas en orden de inicio. `Song` gana una tabla `lyrics` por pista, paralela a sus eventos:
    para cada Note On, el índice de su `Syllable` o ninguno. `Syllable` es `Copy` y de tamaño fijo
    (`MAX_PHONES_PER_SYLLABLE` = 8), así que el audio la copia sin reservar memoria.
  - **En vivo**: la app analiza la letra en el hilo de la GUI y envía un `Box<LyricSheet>` por una
    cola `rtrb` de capacidad 2. La hoja anterior vuelve por una cola de retiro para liberarse fuera
    del audio, el mismo patrón que `Song` (spec 010) y `SampleSwap` (spec 014). El índice de la
    sílaba actual se publica en un atómico para que el panel la resalte. RESET es un evento de la
    misma cola.
- **Motivo**: reutiliza los patrones que ya cumplen el Principio I.
- **Formato del proyecto**: el tipo de pista `"voz"`, el sonido `Sound::Singer(SingerPreset)` y la
  clave opcional `"lyric"` en los clips. `PROJECT_FORMAT_VERSION` sigue en 1, como cuando se agregó
  la pista SAMPLER: un programa anterior rechaza el tipo desconocido con un error claro.

## R10. Partitura y render del CLI

- **Decisión**: `sinte-voz render <partitura> <wav>` convierte la partitura en un proyecto de una
  pista VOZ con un clip y la renderiza con `sinte_preset::studio::render`. Las notas de la
  partitura usan la misma forma que el tipo `Note` del MCP (inicio y duración en negras).
- **Motivo**: así, el render del CLI, el del Studio y el del MCP son el mismo código. La prueba de la
  Historia 5 («la voz de la exportación es idéntica al render») sale gratis, y se respeta la regla
  de `CLAUDE.md` para el MCP («todo render usa el motor del estudio»).

## R11. Campo de letra en el panel (Principio IX)

- **Decisión**: un widget nuevo, `LyricField`. Edita la letra con `egui::TextEdit` usando solo
  tokens de `theme.rs`. En reproducción muestra las sílabas separadas y resalta la actual con el
  acento del módulo. Tiene zona interactiva, así que entra en `hit_rects()` y en el test de
  24 × 24. Se justifica en el `plan.md`.
- **Alternativas**: una etiqueta de solo lectura con la letra cargada desde un archivo. Se descarta
  porque escribir la letra es la interacción principal del programa (Historia 4).

## R12. Rendimiento

- **Estimación**: por muestra, una fuente glotal (unas 10 operaciones), 5 `Svf` (unas 8 cada uno),
  3 `Svf` de fricación y el ruido: menos de 80 operaciones de coma flotante. A 48 kHz son unos
  4 Mflop/s, muy por debajo del 10 % de un núcleo (SC-2207) incluso con los efectos de Sinte. El
  control a 1/32 de la frecuencia de muestreo no se nota en el coste.
- **Verificación**: un benchmark `criterion` (`benches/singer.rs`) con la misma máquina de
  referencia que el de Sinte Sampler.

## Referencias

- Aronson, L. y Furmanski, H. M. (2000). *Características acústicas de las vocales del español
  rioplatense*. Revista Fonoaudiológica 46(2), 12–20.
- Klatt, D. H. (1980). *Software for a cascade/parallel formant synthesizer*. JASA 67(3), 971–995.
- Klatt, D. H. y Klatt, L. C. (1990). *Analysis, synthesis, and perception of voice quality
  variations among female and male talkers*. JASA 87(2), 820–857.
- Fant, G., Liljencrants, J. y Lin, Q. (1985). *A four-parameter model of glottal flow*. STL-QPSR 4.
