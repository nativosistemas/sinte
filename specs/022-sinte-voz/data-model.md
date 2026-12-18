# Data Model: Voz cantada «Sinte Voz» (022)

Los tipos de dominio están en `sinte_core::singer`, salvo que se indique otro lugar. Toda entrada
externa (letra, partitura, preset, proyecto, MIDI, CLI y MCP) se convierte en estos tipos en la
frontera («parse, don't validate», Principio III).

## Letra

### `Lyric` (texto validado)

| Campo | Tipo | Invariante |
|-------|------|-----------|
| `text` | `String` | UTF-8, `1..=MAX_LYRIC_CHARS` (4096) caracteres; sin caracteres de control salvo `\n` |

Se construye con `Lyric::parse(&str) -> Result<Lyric, LyricError>`. El texto se guarda tal como lo
escribió el usuario. La normalización (minúsculas, tildes compuestas) se hace al analizarlo.

### `LyricToken`

| Variante | Origen | Significado |
|----------|--------|-------------|
| `Word(Vec<Syllable>)` | una palabra, ya silabeada | una sílaba por nota |
| `Melisma` | `-` sola, separada por espacios | la nota alarga la vocal anterior con otra altura |
| `Joined(Syllable)` | dos sílabas unidas por `_` | una sola nota (sinalefa) |

El corte manual `/` dentro de una palabra reemplaza al silabeo automático de esa palabra. Los
signos `, . ; : ¿ ? ¡ ! « » " ' ( )` se descartan sin aviso. Cualquier otro carácter fuera del
alfabeto del español (a–z, á é í ó ú ü ñ) se descarta y produce un aviso con su posición.

### `LyricAnalysis` (resultado del análisis, fuera del audio)

| Campo | Tipo | Uso |
|-------|------|-----|
| `syllables` | `Vec<SungSyllable>` | sílabas y melismas en orden, `≤ MAX_SYLLABLES` (2048) |
| `warnings` | `Vec<LyricWarning>` | caracteres ignorados, sílabas sin nota (Historia 1, escenario 3) |

`SungSyllable` = `Syllable(Syllable)` o `Melisma`.

### `Syllable` (`Copy`, tamaño fijo, apta para el audio)

| Campo | Tipo | Invariante |
|-------|------|-----------|
| `phones` | `[Phone; MAX_PHONES_PER_SYLLABLE]` (8) | solo se leen los `len` primeros |
| `len` | `u8` | `1..=8` |
| `nucleus` | `(u8, u8)` | rango `[desde, hasta)` dentro de `phones`; contiene al menos una vocal y sus semivocales (dos o más vocales con sinalefa o `_`) |
| `text` | `[u8; 16]` + `u8` de largo | texto de la sílaba para el panel (recortado a 16 bytes UTF-8 en un límite de carácter) |

Antes del núcleo van las consonantes de ataque y después, las de coda. Una sílaba de 9 fonemas o
más (no existe en español) se rechaza con `LyricError::SyllableTooLong`.

### `LyricError` (lo que ve el usuario)

| Variante | Mensaje (español) |
|----------|-------------------|
| `Empty` | «La letra está vacía.» |
| `TooLong` | «La letra tiene más de 4096 caracteres.» |
| `ControlChar { position }` | «La letra tiene un carácter de control en la posición `<n>`.» |
| `TooManySyllables` | «La letra tiene más de 2048 sílabas.» |
| `SyllableTooLong { word }` | «No se puede cantar la sílaba de «`<word>`»: tiene demasiados sonidos.» |
| `BadJoin { position }` | «El `_` de la posición `<n>` tiene que estar entre dos vocales.» |
| `BadCut { word }` | «El corte manual de «`<word>`» deja una parte sin vocal.» |

`LyricWarning`: `IgnoredChar { ch, position }` («Se ignoró «`<c>`» en la posición `<n>`.»),
`IgnoredWord { word, position }` («Se ignoró «`<w>`» en la posición `<n>`: no tiene vocal.») y
`UnsungSyllables { count }` («`<n>` sílabas quedaron sin nota.»).

## Fonemas

### `Phone` (`Copy`, índice estable `u8`)

`PhoneClass`: `Vowel`, `Glide`, `Stop`, `Approximant`, `Fricative`, `Affricate`, `Nasal`, `Lateral`,
`Tap`, `Trill`.

Las duraciones son nominales: el articulador las comprime (R7). Los formantes de las vocales salen
de R5. Los de las consonantes son valores iniciales adaptados de Klatt (1980): se ajustan con la
prueba de escucha de `quickstart.md` y no tienen criterio de aceptación propio.

| Phone | IPA | Clase | Sonora | Dur. (ms) | Objetivo / notas |
|-------|-----|-------|--------|-----------|------------------|
| `A` `E` `I` `O` `U` | a e i o u | Vowel | sí | (la nota) | F1–F3 de R5; F4 3300, F5 3750; B 60/90/150/200/200 |
| `J` `W` | j w | Glide | sí | 40 | objetivos de /i/ y /u/; amplitud −3 dB |
| `P` `T` `K` | p t k | Stop | no | 60 / 50 / 60 | oclusión en silencio + explosión de 10/10/20 ms; locus F2 900 / 1700 / 1500 Hz |
| `B` `D` `G` | b d g | Stop | sí | 50 | oclusión con murmullo sonoro (F1 200 Hz, −20 dB) + explosión de 5 ms; locus como p t k |
| `BetaA` `DeltaA` `GammaA` | β ð ɣ | Approximant | sí | 50 | F1 300; F2 900 / 1400 / 1300; amplitud −10 dB |
| `F` | f | Fricative | no | 100 | ruido con paso alto de 2000 Hz, débil (−12 dB) |
| `S` | s | Fricative | no | 100 | ruido con paso banda de 5000 Hz (BW 1500) |
| `X` | x | Fricative | no | 90 | ruido con paso banda de 1600 Hz (BW 600) y 3000 Hz (BW 1000) |
| `Sh` | ʃ | Fricative | no | 100 | ruido con paso banda de 2800 Hz (BW 1000) y 4500 Hz (BW 2000) |
| `Yod` | ʝ | Fricative | sí | 60 | F1 300, F2 2200, F3 2900 + ruido débil en 3000 Hz |
| `Zh` | ʒ | Fricative | sí | 90 | ruido con paso banda de 2800 Hz (BW 1000) y 4500 Hz (BW 2000), −6 dB, más la fuente glotal con F1 300, F2 1900 |
| `Yeismo` | — | — | — | — | se realiza como `Yod` (NEUTRO) o `Zh` (RIOPLATENSE) al cantar (R6) |
| `Ch` | tʃ | Affricate | no | 110 | oclusión de 50 ms + fricación de `Sh` de 60 ms |
| `M` `N` `Ny` `Ng` | m n ɲ ŋ | Nasal | sí | 70 / 60 / 80 / 60 | murmullo F1 250, F2 1100 / 1500 / 2100 / 1300, B 100/200/300, −8 dB |
| `L` | l | Lateral | sí | 60 | F1 360, F2 1500, F3 2700 |
| `Tap` | ɾ | Tap | sí | 25 | caída de amplitud de −20 dB; F1 400, F2 1500 |
| `Trill` | r | Trill | sí | 135 | `TRILL_TAPS` (3) golpes de `Tap` con 30 ms de vocal neutra entre ellos |

### Reglas de G2P (resumen; detalle y tabla de pruebas en [contracts/lyric-syntax.md](contracts/lyric-syntax.md))

| Grafía | Contexto | Phone |
|--------|----------|-------|
| `b`, `v` | inicio de frase o tras `m`/`n` | `B`; si no, `BetaA` |
| `d` | inicio de frase o tras `n`/`l` | `D`; si no, `DeltaA` |
| `g` (+ a, o, u, consonante), `gu` (+ e, i) | inicio de frase o tras `n` | `G`; si no, `GammaA` |
| `g` (+ e, i), `j` | — | `X` |
| `c` (+ e, i), `z`, `s` | — | `S` (seseo) |
| `c` (+ a, o, u, consonante), `qu` (+ e, i), `k` | — | `K` |
| `ch` | — | `Ch` |
| `ll`, `y` consonántica | — | `Yeismo` |
| `y` | final de palabra o sola («y») | `I` o `J`, según el silabeo |
| `ñ` | — | `Ny` |
| `n` | antes de `K`, `G`, `GammaA`, `X` | `Ng` |
| `r` | inicio de palabra, tras `l`, `n`, `s` | `Trill`; si no, `Tap` |
| `rr` | — | `Trill` |
| `h` | — | (muda) |
| `x` | palabras de la lista de excepciones | `X`; si no, `K` + `S` |
| `w` | — | `W` (o `U` si es núcleo) |
| `ü` | en `güe`, `güi` | `W` |

## Notas cantadas y control

### `SungNote` (`Copy`)

| Campo | Tipo | Invariante |
|-------|------|-----------|
| `note` | `Note` | 0–127 |
| `velocity` | `u8` | 1–127 |
| `syllable` | `Option<SungSyllable>` | `None` = canta la vocal de VOWEL |

El final de la nota no viaja en `SungNote`: el render y el Studio lo programan aparte con
`Singer::schedule_off(note, due_in)`, que el articulador usa para colocar la coda antes del Note Off.

### Cola de agenda

`Singer::schedule(note: SungNote, due_in: u32)` guarda la nota en un array de
`SINGER_SCHEDULE_CAPACITY` (16) entradas ordenadas por `due_in`. Si está llena, se descarta la más
lejana y se suma 1 a `EngineMetrics::dropped_events` (Principio VI). `clear_schedule()` la vacía al
saltar el cursor, al hacer loop o al parar.

### `LyricSheet` (modo en vivo)

| Campo | Tipo | Invariante |
|-------|------|-----------|
| `syllables` | `Box<[SungSyllable]>` | `≤ MAX_SYLLABLES`; se reserva fuera del audio |

Viaja como `Box<LyricSheet>` por `LyricLink` (cola `rtrb` de capacidad 2, ida y retiro, el mismo
patrón que `SampleLink`). El cursor (`u32`) vive en el motor. Se publica en
`SingerShared::current_syllable` (`AtomicU32`) y vuelve a 0 con `SingerCommand::Reset` o al llegar
una hoja nueva.

### `VoiceFrame` (de la articulación al motor, cada `SINGER_CONTROL_FRAMES` = 32 frames)

| Campo | Tipo | Rango |
|-------|------|-------|
| `from`, `to` | `Phone` | fonemas entre los que se está pasando (ya sin `Yeismo`) |
| `blend` | `f32` | 0–1: avance de la transición de los formantes de `from` a `to` |
| `level_blend` | `f32` | 0–1: avance del nivel (voz y ruido); llega a 1 en `SINGER_LEVEL_RAMP_MS` (6 ms) |
| `next` | `(Phone, PhonePart)` | tramo siguiente, para la transición VC anticipada |
| `anticipation` | `f32` | 0–`ANTICIPATION_DEPTH`: cuánto se acercan ya los formantes a los de `next` (últimos `ANTICIPATION_MS` de una vocal seguida de consonante) |
| `f0_hz` | `f64` | `[VOICE_MIN_HZ, VOICE_MAX_HZ]` = [50, 1600], con portamento y vibrato aplicados |
| `level` | `f32` | 0–1 (envolvente ADSR × velocidad) |
| `breath`, `tension` | `f32` | 0–1 (de los parámetros) |
| `formant_scale` | `f32` | `1 + FORMANT` = [0,5, 1,5] |

La sonoridad y el ruido de fricción no viajan en el frame: `FormantBackend` los saca de la clase
de `from` y `to` (`phones::formant_target`) y los mezcla con `blend`.

Estados del articulador por nota: `Idle → Onset → Nucleus → Coda → Release → Idle`. Una nota nueva
en legato salta de `Nucleus` o `Coda` al `Onset` de la siguiente sin pasar por `Release`
(Historia 4, escenario 2).

## Parámetros (`SingerParamId`, 23, índice estable; los nuevos van al final)

Los parámetros marcados con «= Sinte» comparten clave, rango, curva, unidad y valor por defecto con
`ParamId`, como en el sampler (spec 014).

| # | Clave | Etiqueta | Rango | Defecto | Unidad / curva |
|---|-------|----------|-------|---------|----------------|
| 0 | `tension` | TENSION | 0–1 | 0,5 | % lineal |
| 1 | `breath` | BREATH | 0–1 | 0,1 | % lineal |
| 2 | `formant` | FORMANT | −0,5–0,5 | 0 | % lineal (escala `1 + x`) |
| 3 | `vowel` | VOWEL | A, E, I, O, U | A | opciones |
| 4 | `dialect` | DIALECT | NEUTRO, RIOPLATENSE | RIOPLATENSE | opciones |
| 5 | `vibrato` | VIBRATO | 0–100 | 30 | cents |
| 6 | `vib_rate` | VIB RATE | 3–9 | 5,5 | Hz |
| 7 | `vib_delay` | VIB DELAY | 0–1000 | 300 | ms |
| 8 | `portamento` | PORTAMENTO | 0–500 | 60 | ms (exponencial) |
| 9 | `vel_sens` | VEL SENS | 0–1 | 0,5 | % lineal |
| 10–13 | `attack` `decay` `sustain` `release` | ADSR | = Sinte | attack 10 ms, release 120 ms | = Sinte |
| 14–20 | `chorus_mode` `delay_time` `delay_feedback` `delay_mix` `reverb_size` `reverb_damp` `reverb_mix` | efectos | = Sinte | = Sinte | = Sinte |
| 21–22 | `volume` `pan` | salida | = Sinte | = Sinte | = Sinte |

- **Vibrato**: senoidal. Empieza VIB DELAY después del inicio de la vocal y crece en
  `VIBRATO_FADE_MS` (200 ms). Se reinicia con cada nota que no está en legato.
- **Velocidad**: ganancia `10^((v/127 − 1) · VEL SENS · SINGER_VELOCITY_RANGE_DB / 20)`, con
  `SINGER_VELOCITY_RANGE_DB` = 24. Además, la tensión efectiva sube hasta
  `VEL_TENSION_BOOST` (0,2) con la velocidad (Historia 3, escenario 5: más fuerte y más brillante).

## Archivos

### `SingerPreset` (`sinte_preset::singer`)

Formato `sinte-voz-preset` v1 en `<presets>/voz/<nombre>.json`. Lleva los 23 parámetros por
clave y nunca la letra (FR-2214). Detalle en [contracts/file-formats.md](contracts/file-formats.md).

Presets de fábrica:

| Nombre | Cambios respecto de Init |
|--------|--------------------------|
| Init | valores por defecto |
| Tenor | TENSION 0,6, VIBRATO 35, reverb 0,2 |
| Soprano | FORMANT +0,18, TENSION 0,55, VIBRATO 45, VIB RATE 5,8, reverb 0,25 |
| Susurro | BREATH 1, VIBRATO 0, PORTAMENTO 30 |

### `Score` (partitura, `sinte_preset::singer::score`)

Formato `sinte-voz-score` v1 (ver [contracts/file-formats.md](contracts/file-formats.md)).

| Campo | Tipo | Invariante |
|-------|------|-----------|
| `name` | `String` | `validate_name` |
| `tempo` | `f32` | `MIN_TEMPO_BPM..=MAX_TEMPO_BPM` (40–300) |
| `sound` | `ScoreSound` | `{"preset": "<nombre>"}` (usuario o fábrica) o `{"params": {clave: valor}}` |
| `dialect` | `Option<Dialect>` | si está, reemplaza el DIALECT del sonido |
| `lyric` | `Lyric` | — |
| `notes` | `Vec<ScoreNote>` | `1..=MAX_SCORE_NOTES` (2048); inicio + duración `≤ STUDIO_MAX_TICKS` |

`ScoreNote` = `{note, start, length, velocity?}` con la misma forma y las mismas reglas que el tipo
`Note` de `sinte-mcp` (negras → ticks a 960 por negra).

### Cambios en el Studio

| Tipo | Cambio |
|------|--------|
| `TrackKind` (`sinte_core::studio::shared`) | `Singer`, código 4, clave `"voz"`; botón **+ VOZ** |
| `Slot` (`sinte_core::studio::engine`) | `singer: Singer` y su `LyricLink`, reservados al crear el motor como los demás |
| `Clip` (`sinte_core::studio::arrangement`) | `lyric: Option<Lyric>`; `Clip::with_lyric`; la letra viaja en las copias del historial |
| `Song` (`sinte_core::studio::song`) | `lyrics: [Vec<Option<SungSyllable>>; STUDIO_MAX_TRACKS]`, paralela a los eventos de cada pista (`None` en los que no son Note On o no tienen sílaba; `SungSyllable` es `Copy`) |
| `Sound` (`sinte_preset::studio::format`) | `Singer(SingerPreset)` |
| `AutoTarget` (`sinte_core::studio::automation`) | `Singer(SingerParamId)`, clave `voz:<clave>` (por ejemplo `voz:vibrato`) |

Reparto de la letra al compilar la `Song`: las notas del clip se ordenan por inicio (en empate, la
más aguda primero, para elegir la misma que suena con prioridad a la última). Cada `Syllable` o
`Melisma` se asigna a la nota siguiente. Una nota sin sílaba canta VOWEL. Las sílabas que sobran se
informan con `UnsungSyllables` en el panel del clip.

## Constantes nuevas (`sinte-core/src/constants.rs`)

| Constante | Valor | Uso |
|-----------|-------|-----|
| `MAX_LYRIC_CHARS` | 4096 | largo de la letra |
| `MAX_SYLLABLES` | 2048 | sílabas por letra |
| `MAX_PHONES_PER_SYLLABLE` | 8 | tamaño de `Syllable` |
| `MAX_SCORE_NOTES` | 2048 | notas por partitura |
| `SINGER_CONTROL_FRAMES` | 32 | periodo del `VoiceFrame` |
| `SINGER_SCHEDULE_CAPACITY` | 16 | cola de agenda |
| `SINGER_LOOKAHEAD_MS` | 500 | ventana de agenda del Studio |
| `MAX_ONSET_LEAD_MS` | 250 | adelanto máximo de las consonantes de ataque |
| `LIVE_ONSET_MAX_MS` | 40 | ataque comprimido en vivo |
| `MIN_VOWEL_MS` | 30 | vocal mínima de una nota |
| `GLIDE_MS` | 40 | semivocal dentro del núcleo |
| `TRANSITION_VV_MS`, `TRANSITION_CV_MS`, `TRANSITION_VC_MS` | 60, 40, 30 | transiciones entre clases |
| `TRILL_TAPS` | 3 | golpes de la /r/ |
| `FORMANT_COUNT` | 5 | resonadores de la cascada |
| `VOICE_MIN_HZ`, `VOICE_MAX_HZ` | 50, 1600 | saturación de f0 |
| `GLOTTAL_OQ_TENSE`, `GLOTTAL_OQ_LAX` | 0,40, 0,80 | cociente de apertura |
| `GLOTTAL_JITTER_RATIO` | 0,004 | jitter |
| `GLOTTAL_SHIMMER_DB` | 0,3 | shimmer |
| `VIBRATO_FADE_MS` | 200 | entrada del vibrato |
| `SINGER_VELOCITY_RANGE_DB` | 24 | rango de la velocidad |
| `VEL_TENSION_BOOST` | 0,2 | brillo por velocidad |
| `SINGER_LYRIC_QUEUE_CAPACITY` | 2 | `LyricLink` |
