# Feature Specification: Voz cantada «Sinte Voz» (022)

**Feature**: `022-sinte-voz` · **Creada**: 2026-12-17 · **Estado**: borrador

**Entrada**: descripción del usuario: «Un programa nuevo dentro del workspace de Sinte, con la misma
filosofía, que cante como Synthesizer V, ACE Studio u OpenUtau: se escriben notas y una letra y el
programa las canta. Empezar por síntesis de formantes, en español, y dejar la síntesis concatenativa y
la neuronal para más adelante.»

## Contexto

Sinte Osc, Sinte Drums y Sinte Sampler son instrumentos: tocan notas, pero ninguno puede decir una
palabra. Los programas de voz cantada (Vocaloid, UTAU, Synthesizer V, ACE Studio, OpenUtau) suman una
segunda entrada a cada nota: la **sílaba** que se canta. Con la melodía y la letra, el programa genera una
voz que pronuncia la letra afinada a la melodía.

Sinte Voz es el quinto programa del workspace. Genera la voz por **síntesis de formantes**: una fuente
glotal (el pulso de las cuerdas vocales más un poco de aire) pasa por un banco de filtros resonantes que
imita el tracto vocal. Cada vocal y cada consonante es un conjunto de formantes, ruido y tiempos, y el motor
pasa de un fonema al siguiente de forma continua (coarticulación). Es síntesis pura, como Sinte Drums: no
necesita samples ni modelos entrenados. Es determinista y cumple todas las reglas del hilo de audio.

El idioma de la v1 es el **español**. Su escritura es casi fonética, así que la letra se pasa a fonemas con
reglas, sin diccionario. La v1 no busca el realismo de Synthesizer V: busca una voz **inteligible,
afinada y expresiva** (vibrato, portamento, aire), con carácter propio.

La filosofía es la de siempre: pocas cosas, bien hechas y comprobadas. Esta spec no cambia el sonido de
Sinte Osc, Sinte Drums ni Sinte Sampler. En Sinte Studio solo agrega el tipo de pista VOZ. Si el plan necesita
una regla nueva de la constitución (por ejemplo, para el texto de la letra en el estado compartido), la
propone como enmienda.

## Clarifications

### Session 2026-12-17

- Q: ¿Programa dentro del workspace de Sinte o repositorio aparte? → A: Dentro del workspace, como quinto
  programa, reutilizando `sinte-core`, `sinte-preset`, `sinte-gui` y Sinte Studio.
- Q: ¿Qué técnica de síntesis usa la v1? → A: Formantes. La concatenativa (bancos de voz grabados) y la
  neuronal quedan fuera de esta spec.
- Q: ¿Qué historias entran en la primera implementación? → A: Las seis, en un solo PR.
- Q: ¿Qué dialecto usa Init por defecto? → A: RIOPLATENSE (FR-2204).
- Q: En RIOPLATENSE, ¿*ll*/*y* sordas [ʃ] o sonoras [ʒ]? → A: Sonoras [ʒ] (FR-2204).
- Q: ¿Quién hace la prueba de escucha? → A: Una sola persona, el autor del proyecto (SC-2204).

## Escenarios de usuario y pruebas *(obligatorio)*

### Historia 1 - Cantar una partitura con letra desde la línea de comandos (Prioridad: P1)

Como músico, quiero escribir una melodía y su letra en un archivo y obtener un WAV con la voz que canta esa
letra en esas notas.

**Por qué esta prioridad**: es el núcleo del programa. Sin interfaz, ya permite probar y usar la voz, y todo
lo demás (app, Studio, MCP) se construye sobre este render.

**Prueba independiente**: `sinte-voz render partitura.json salida.wav` con «Cielito lindo» (cuatro
compases). El WAV se escucha afinado y con la letra reconocible, y dos renders seguidos son idénticos bit a
bit.

**Escenarios de aceptación**:

1. **Dado** una partitura con la nota 69 (La 440 Hz) y la sílaba «la», **cuando** la renderizo, **entonces**
   la parte vocal de la nota está afinada a 440 Hz (±5 cents) y la /l/ suena antes de la vocal.
2. **Dado** la letra «ca-sa» sobre dos notas, **cuando** la renderizo, **entonces** la /a/ de cada sílaba
   empieza en el tiempo de su nota y la /k/ y la /s/ suenan justo antes.
3. **Dado** una letra con una palabra de más sílabas que notas, **cuando** la renderizo, **entonces** el
   render no falla: las sílabas que sobran no se cantan y la salida informa cuántas quedaron sin nota.
4. **Dado** las mismas partitura y parámetros, **cuando** renderizo dos veces, **entonces** los dos WAV son
   idénticos.

---

### Historia 2 - La letra se escribe como texto normal (Prioridad: P1)

Como músico, quiero escribir la letra como la escribiría en papel («Ay, ay, ay, ay, canta y no llores») y que
el programa la separe en sílabas y las reparta sobre las notas en orden.

**Por qué esta prioridad**: separar en sílabas a mano es lento y es el error más común en estos programas.

**Prueba independiente**: una tabla de prueba de al menos 200 palabras con su silabeo esperado (diptongos,
hiatos con tilde, grupos *pr*, *bl*, *tr*, *ll*, *rr*, *ch*, *qu*, *gu*, *güe*) pasa entera.

**Escenarios de aceptación**:

1. **Dado** la letra «canción», **entonces** se canta en dos notas: «can» y «ción».
2. **Dado** la letra «país», **entonces** son dos sílabas (hiato con tilde), y «paisaje» son tres.
3. **Dado** la letra «la_a-mo» (sinalefa marcada con `_`), **entonces** «la a» se canta en una sola nota.
4. **Dado** una nota con la marca `-` en lugar de sílaba, **entonces** esa nota alarga la vocal de la sílaba
   anterior con la nueva altura (melisma), sin volver a articular la consonante.
5. **Dado** la palabra «guerra», «queso», «pingüino» o «cielo», **entonces** se pronuncian /ˈge.ra/,
   /ˈke.so/, /piŋˈgwi.no/ y /ˈsje.lo/ (con seseo).

---

### Historia 3 - Elegir la voz y darle expresión (Prioridad: P1)

Como músico, quiero cambiar el carácter de la voz (más grave o más aguda de timbre, más o menos aire, más o
menos tensa) y su expresión (vibrato, portamento, dinámica) para que no suene siempre igual.

**Por qué esta prioridad**: una voz sin vibrato ni portamento suena a robot. Con estos controles la v1 ya es
musical.

**Prueba independiente**: el mismo render con VIBRATO en 0 y en 50 cents muestra, en la curva de altura,
una oscilación de ±50 cents a la frecuencia elegida, que empieza después de VIB DELAY.

**Escenarios de aceptación**:

1. **Dado** dos notas seguidas sin silencio entre ellas, **cuando** PORTAMENTO es 100 ms, **entonces** la
   altura pasa de una a otra en unos 100 ms y no salta.
2. **Dado** una nota larga, **cuando** VIBRATO es mayor que 0, **entonces** el vibrato empieza después de VIB
   DELAY y crece de forma gradual.
3. **Dado** que subo FORMANT, **entonces** todas las formantes suben en la misma proporción (timbre más
   «pequeño») y la afinación no cambia.
4. **Dado** que subo BREATH, **entonces** crece la parte de ruido en la voz y la vocal se sigue entendiendo.
5. **Dado** dos notas con velocidad 40 y 110, **entonces** la segunda suena más fuerte y más brillante.

---

### Historia 4 - Escribir y tocar en el programa (Prioridad: P2)

Como músico, quiero abrir Sinte Voz, escribir la letra en el panel y tocar la melodía con el teclado o con
MIDI: cada nota canta la sílaba siguiente.

**Por qué esta prioridad**: tocar en vivo es la forma de Sinte, pero el canto en vivo tiene un límite
conocido (ver Edge Cases), así que va después del render.

**Prueba independiente**: con la letra «do-re-mi» cargada, tres pulsaciones cantan «do», «re» y «mi». La
cuarta vuelve a «do», y RESET vuelve al principio en cualquier momento.

**Escenarios de aceptación**:

1. **Dado** una letra cargada, **cuando** toco una nota, **entonces** se canta la sílaba actual, el panel la
   resalta y avanza a la siguiente al soltar.
2. **Dado** que toco una nota nueva antes de soltar la anterior (legato), **entonces** la voz pasa a la
   sílaba nueva con portamento, sin cortar el sonido.
3. **Dado** que no hay letra, **cuando** toco una nota, **entonces** la voz canta la vocal de VOWEL («a» por
   defecto).
4. **Dado** que guardo la voz como preset, **cuando** la cargo otro día, **entonces** vuelven los
   parámetros de la voz. La letra no forma parte del preset.

---

### Historia 5 - Pista VOZ en Sinte Studio (Prioridad: P2)

Como músico, quiero agregar una pista VOZ en el estudio, grabar la melodía en un clip, escribir la letra del
clip y exportar la canción con la voz.

**Por qué esta prioridad**: el estudio es donde la voz se junta con Sinte, Drums y Sampler. En el estudio
las notas se conocen de antemano, así que las consonantes salen a tiempo.

**Prueba independiente**: un proyecto con una pista DRUMS y una pista VOZ se exporta con `sinte-studio
render`. La voz de la exportación es idéntica al render de la Historia 1 con las mismas notas y la misma
letra.

**Escenarios de aceptación**:

1. **Dado** un clip VOZ con notas, **cuando** escribo su letra, **entonces** las sílabas se reparten sobre
   las notas del clip en orden y el clip las muestra.
2. **Dado** un clip VOZ, **cuando** lo duplico o lo muevo, **entonces** su letra va con él.
3. **Dado** un proyecto guardado con pistas VOZ, **cuando** lo abro, **entonces** cada clip conserva su
   letra y cada pista, su voz.
4. **Dado** que reproduzco el proyecto, **entonces** las consonantes empiezan antes del tiempo de su nota,
   igual que en el render.

---

### Historia 6 - Cantar desde Claude (MCP) (Prioridad: P3)

Como usuario de `sinte-mcp`, quiero pedirle a un asistente que guarde una partitura con letra y la
renderice a WAV.

**Por qué esta prioridad**: es poco trabajo (el render ya existe) y sigue el camino de la spec 020.

**Prueba independiente**: las herramientas `voz_save_score` y `voz_render` pasan los tests de protocolo
y nunca escriben fuera de la carpeta de trabajo.

**Escenarios de aceptación**:

1. **Dado** una partitura válida, **cuando** el asistente llama a `voz_render`, **entonces** se escribe el WAV
   en la carpeta de trabajo y nada se sobrescribe sin `overwrite`.
2. **Dado** una letra o partitura inválida, **entonces** la herramienta devuelve el error en español y no
   escribe nada.

---

### Edge Cases

- **Canto en vivo y consonantes**: en vivo no se sabe cuándo llega la próxima nota. La consonante inicial
  empieza al pulsar la tecla, comprimida a `LIVE_ONSET_MAX_MS` como mucho, y la vocal llega un poco tarde.
  Es una limitación documentada, no un error. En el render y en el Studio no pasa.
- **Notas muy cortas**: si la nota es más corta que sus consonantes, las consonantes se comprimen en
  proporción y la vocal dura al menos `MIN_VOWEL_MS`. Si ni así cabe, se canta solo la vocal.
- **Notas solapadas en la partitura**: la voz es monofónica. Una nota que empieza antes de que termine la
  anterior la corta (prioridad a la última nota, como el modo MONO de Sinte Osc).
- **Texto que no es español**: los caracteres que no son letras del español (incluidas las vocales con
  tilde, la ü y la ñ) ni signos de FR-2201 se ignoran y se informan. «k» y «w» se leen /k/ y /w/; «x» se lee /ks/ (/x/ en
  «México», si está en la lista de excepciones del plan).
- **Letra enorme**: más de `MAX_LYRIC_CHARS` caracteres o de `MAX_SYLLABLES` sílabas se rechaza en la
  frontera con el motivo en español.
- **Notas extremas**: la frecuencia se satura a `[VOICE_MIN_HZ, VOICE_MAX_HZ]`. Fuera de ese rango la voz no
  se vuelve inestable: se queda en el extremo.
- **Partitura dañada**: JSON inválido, números NaN o fuera de rango y tipos de pista desconocidos se
  rechazan o se saturan según el Principio II, igual que los presets.

## Requisitos *(obligatorio)*

### Requisitos funcionales

**Letra y fonemas**

- **FR-2201**: La letra se escribe como texto UTF-8. Signos propios: espacio = separa palabras; `-` como
  sílaba sola = melisma; `_` = une dos sílabas en una nota (sinalefa); `/` dentro de una palabra = corte de
  sílaba manual que reemplaza al automático; la puntuación (`, . ; : ¿ ? ¡ !`) se ignora para el silabeo.
- **FR-2202**: Silabeo automático del español por reglas: grupos consonánticos inseparables
  (*pr, br, tr, dr, cr, gr, fr, pl, bl, cl, gl, fl*), dígrafos (*ch, ll, rr, qu, gu*), diptongos y triptongos
  con *i/u* átonas, hiatos de vocales abiertas y de *í/ú* con tilde.
- **FR-2203**: Conversión de letra a fonemas por reglas (sin diccionario) con este inventario:
  vocales /a e i o u/; semivocales /j w/; oclusivas /p t k b d g/ con sus alófonos aproximantes
  [β ð ɣ] entre vocales; fricativas /f s x/; africada /tʃ/; nasales /m n ɲ/ (con [ŋ] antes de /k g/);
  laterales /l/; vibrantes /ɾ/ y /r/; /ʝ/ para *ll* y *y* consonántica.
- **FR-2204**: Parámetro DIALECT con dos valores en la v1: NEUTRO (seseo y yeísmo: *ll*/*y* = [ʝ]) y
  RIOPLATENSE (*ll*/*y* = [ʒ], sonora). El valor por defecto es RIOPLATENSE. La distinción /θ/ y la /ʎ/ quedan fuera de alcance.
- **FR-2205**: El resultado del análisis (sílabas, fonemas y qué nota canta cada sílaba) se puede ver sin
  renderizar: `sinte-voz phonemes "<letra>"` lo imprime en IPA.

**Motor de voz**

- **FR-2206**: Fuente glotal: un tren de pulsos con un modelo glotal de forma continua (el plan elige
  entre Rosenberg y LF y lo justifica en `research.md`), afinado a la nota con la misma precisión que el
  oscilador de Sinte, más ruido de aspiración modulado por el pulso. Un jitter y un shimmer pequeños,
  con semilla, evitan el sonido de máquina sin romper el determinismo.
- **FR-2207**: Tracto vocal: banco de `FORMANT_COUNT` (5) resonadores en paralelo o en cascada (decisión del
  plan), con frecuencia, ancho de banda y ganancia por fonema tomados de una tabla de formantes del español
  documentada en `data-model.md` con su fuente.
- **FR-2208**: Consonantes: fricativas = ruido filtrado con su forma espectral; oclusivas = silencio más
  explosión breve y la transición de formantes hacia la vocal; nasales = murmullo nasal con la boca
  cerrada; /ɾ/ = una interrupción breve; /r/ = `TRILL_TAPS` (3) interrupciones; las sonoras llevan además
  la fuente glotal.
- **FR-2209**: Coarticulación: las formantes pasan de un fonema al siguiente con una curva suave de duración
  propia de cada par de clases de fonemas. Ningún parámetro del tracto salta de golpe (no hay clics).
- **FR-2210**: Tiempos: la primera vocal de cada sílaba empieza exactamente en el inicio de su nota. Las
  consonantes de ataque se colocan antes, robando tiempo al final de la nota anterior o al silencio. Las
  consonantes de coda («sol», «más») van al final de la nota.
- **FR-2211**: La voz es monofónica: un cantante. Prioridad a la última nota y legato con portamento.
- **FR-2212**: Sinte Voz implementa el trait `Instrument` y cumple su contrato: render en bloques igual al
  render de una vez, salida finita en `[-1, 1]` y nada de reservas, locks, logs ni panics en el audio
  (Principio I). La letra ya analizada se entrega al motor fuera del hilo de audio, en búferes de tamaño
  fijo reservados antes de arrancar.

**Parámetros**

- **FR-2213**: Parámetros de la voz, cada uno con su rango, su unidad y su valor por defecto en
  `data-model.md`:
  - Timbre: FORMANT (desplazamiento de formantes, ±50 %), BREATH (aire), TENSION (pulso glotal más
    blando o más tenso), DIALECT, VOWEL (vocal sin letra).
  - Expresión: VIBRATO (profundidad en cents), VIB RATE, VIB DELAY, PORTAMENTO (ms), VEL SENS
    (cuánto cambia la velocidad el volumen y el brillo).
  - Salida: ADSR de amplitud, VOLUME, PAN y los efectos de Sinte (chorus, delay y reverb), reutilizados
    sin cambios.
- **FR-2214**: Presets en JSON legible (`sinte-voz-preset`) en la subcarpeta `voz/` del directorio de
  presets, con al menos 4 de fábrica: Init, Soprano, Tenor y Susurro. El preset guarda la voz, nunca la letra.

**Partitura y programas**

- **FR-2215**: Partitura en JSON (`sinte-voz-score`): tempo, notas (inicio y duración en ticks, nota MIDI,
  velocidad), letra, preset y DIALECT. Se valida como entrada no confiable (Principio III).
- **FR-2216**: Binario `sinte-voz` con los comandos `render <partitura> <wav>`, `phonemes "<letra>"`,
  `presets` y `play` (la app con panel). `render` acepta `--preset` y `--tail`, y respeta los límites de
  render de los otros programas.
- **FR-2217**: Panel de Sinte Voz con el sistema de diseño de Sinte (Principio IX). Módulos en orden de
  señal: FUENTE (TENSION, BREATH, VOWEL) → TRACTO (FORMANT, DIALECT) → EXPRESIÓN (vibrato, portamento) →
  SALIDA (ADSR, efectos). Encima, un campo LETRA que resalta la sílaba actual, con RESET. El campo de texto
  es un widget nuevo: su justificación va en el `plan.md`.
- **FR-2218**: Sinte Studio: botón **+ VOZ** y tipo de pista VOZ. Cada clip VOZ guarda su letra. EDIT abre el
  panel de la voz y un campo para la letra del clip. Duplicar, mover, deshacer y rehacer conservan la
  letra. La exportación y `sinte-studio render` usan el mismo motor que `sinte-voz render`.
- **FR-2219**: `sinte-mcp`: herramientas `voz_save_preset`, `voz_save_score` y `voz_render`, añadidas a
  `contracts/mcp-tools.md` y a `TOOLS`, con las reglas de `Workspace`.
- **FR-2220**: Errores de la letra y de la partitura en español, con la posición del problema (palabra o
  nota), sin rutas internas (Principio III).

### Key Entities

- **Letra**: texto del usuario con sus signos (FR-2201). Se valida y se limita en la frontera.
- **Sílaba**: parte de la letra que canta una nota: fonemas de ataque, núcleo vocálico (con semivocales) y
  coda, o la marca de melisma.
- **Fonema**: unidad de sonido del inventario (FR-2203) con su clase (vocal, oclusiva, fricativa…), sus
  formantes objetivo y sus tiempos.
- **Nota cantada**: nota de la partitura (o del clip) con la sílaba que le toca.
- **Partitura**: tempo, notas, letra, preset y dialecto (FR-2215).
- **Preset de voz**: parámetros de FR-2213, sin letra.
- **Clip VOZ**: clip del Studio con sus notas y su letra.

## Criterios de éxito *(obligatorio)*

### Resultados medibles

- **SC-2201**: Afinación: la parte vocal de cada nota entre MIDI 40 y 84 está a ±5 cents de su frecuencia, a
  44,1 y 48 kHz, con VIBRATO en 0.
- **SC-2202**: Vocales: en un render de cada vocal sostenida, F1 y F2 medidos están dentro del ±10 % de los
  valores de la tabla de formantes del `data-model.md`.
- **SC-2203**: Silabeo y fonemas: la tabla de prueba de la Historia 2 (≥ 200 palabras) pasa al 100 %.
- **SC-2204**: Inteligibilidad (prueba de escucha manual, documentada en `quickstart.md`): una persona que
  habla español (el autor del proyecto) identifica al menos el 90 % de las vocales aisladas y al menos el 70 % de las palabras de
  una lista de 30 palabras cantadas en una sola nota.
  *Resultado (2026-12-17): vocales 5/5 ✅, palabras 13/30 ❌ en la mejor ronda — ver `escucha/resultados.md`; la inteligibilidad de palabras queda para la spec 023.*
- **SC-2205**: Determinismo: con la misma partitura, preset y frecuencia de muestreo, dos renders son
  idénticos bit a bit, y el render en bloques de cualquier tamaño es igual al render de una vez.
- **SC-2206**: Propiedad: salida finita y en `[-1, 1]` para cualquier combinación de parámetros, letras y
  notas válidas (`proptest`).
- **SC-2207**: Tiempo real: una voz con todos los efectos usa menos del 10 % de un núcleo a 48 kHz con
  búferes de 128 frames en la máquina de referencia del CI.
- **SC-2208**: Los proyectos y presets existentes de Sinte, Drums, Sampler y Studio cargan y suenan igual
  que antes (sus tests de render no cambian).

## Supuestos

- Los usuarios cantan en español. Otros idiomas necesitan una spec nueva cada uno.
- La v1 tiene un solo timbre base (formantes de adulto), que FORMANT y TENSION llevan hacia voces más
  agudas o más graves. No imita a ningún cantante real.
- La tabla de formantes sale de la bibliografía fonética del español (fuente citada en `data-model.md`), no de
  grabaciones propias.
- La máquina de referencia y los límites (`MAX_LYRIC_CHARS`, `MAX_SYLLABLES`, `LIVE_ONSET_MAX_MS`,
  `MIN_VOWEL_MS`, `VOICE_MIN_HZ`, `VOICE_MAX_HZ`) se fijan en el `plan.md` y viven en
  `sinte-core/src/constants.rs`.

## Fuera de alcance

- Síntesis concatenativa con bancos de voz grabados (posible spec 023, sobre la base del Sampler) y
  síntesis neuronal (DiffSinger u otras).
- Plugin CLAP/VST3 y versión web de Sinte Voz: specs propias, como pasó con los otros programas
  (008, 015–018).
- Varias voces a la vez o coro, armonías automáticas.
- Editor de curvas de altura dibujadas a mano y editor de notas tipo piano roll. La v1 usa las notas
  grabadas o las de la partitura.
- Importar UST, USTX, VSQX, MusicXML o MIDI con letra.
- Otros idiomas, la distinción /θ/ y la /ʎ/, el canto con voz de pecho o de cabeza por separado, el
  *growl* y otros efectos vocales.
