# Feature Specification: Sampler «Sinte Sampler» (014)

**Feature**: `014-sinte-sampler` · **Creada**: 2026-12-13 · **Estado**: borrador

**Entrada**: descripción del usuario: «Sinte Sampler (spec 014): nuevo instrumento sampler que implementa
el trait Instrument, con binario sinte-sampler y pista en el Studio. MVP: un sample WAV por instrumento
cargado en RAM fuera del hilo de audio (validado como entrada no confiable: cabecera, tamaño y duración
máximos), nota raíz y transposición por teclado, polifonía con robo de voces, velocity, ADSR, filtro y
efectos reutilizados del sinte, modos one-shot y loop con puntos de loop y crossfade anti-clic,
interpolación lineal, carga por arrastrar y soltar en la GUI, presets y estado del plugin CLAP/VST3.
Fuera de alcance: multi-sample/zonas, capas de velocity, round robin, SFZ, time-stretch y streaming
desde disco.»

## Contexto

Sinte genera su sonido con osciladores y Sinte Drums con síntesis de percusión. Ninguno puede tocar un
sonido grabado. Sinte Sampler es un instrumento nuevo y aparte: carga **un** archivo de audio (un
*sample*) y lo toca en todo el teclado, más agudo o más grave según la nota. Encima del sample usa la
misma envolvente, el mismo filtro y los mismos efectos que Sinte, el mismo sistema de diseño y la misma
biblioteca de presets.

La filosofía es la de siempre: pocas cosas, bien hechas y comprobadas. Esta spec no cambia el
comportamiento de Sinte, Sinte Drums ni Sinte Studio salvo para añadir el tipo de pista SAMPLER al Studio.
Si el plan necesita una regla nueva de la constitución (por ejemplo, para la posición de reproducción
del sample), la propone como enmienda.

## Clarifications

### Session 2026-12-13

- Q: ¿El estado del plugin y los proyectos del Studio guardan solo la ruta del sample, una copia del audio o
  ambas? → A: Solo la ruta. Si el archivo se mueve o se borra, el resto del sonido se restaura, el
  instrumento queda en silencio y el panel indica qué sample falta (FR-1462, FR-1463).

## Escenarios de usuario y pruebas *(obligatorio)*

### Historia 1 - Cargar un sample y tocarlo en el teclado (Prioridad: P1)

Como músico, quiero arrastrar un archivo WAV a la ventana y tocarlo con el teclado o con MIDI: en la nota
raíz suena tal cual, y en las demás notas suena más agudo o más grave.

**Por qué esta prioridad**: es el sampler mínimo; sin esto no hay producto.

**Prueba independiente**: se abre la app, se suelta un WAV de una nota La 440 Hz grabada con nota raíz 69,
se toca la nota 69 y la 81; un render offline muestra que la 81 suena a 880 Hz y dura la mitad.

**Escenarios de aceptación**:

1. **Dado** un sample cargado con nota raíz 60, **cuando** toco la nota 60, **entonces** el audio de salida
   reproduce el sample a su velocidad original (sin cambio de tono).
2. **Dado** la misma situación, **cuando** toco la nota 72, **entonces** el sample suena una octava más
   agudo (doble de frecuencia y mitad de duración); con la 48, una octava más grave.
3. **Dado** un sample grabado a una frecuencia de muestreo distinta de la del dispositivo, **cuando** toco la
   nota raíz, **entonces** suena con su tono y su duración originales.
4. **Dado** un sample sonando, **cuando** suelto la tecla, **entonces** el sonido termina con la fase de
   release de la envolvente, sin chasquido.
5. **Dado** que suelto un archivo nuevo mientras suenan notas, **entonces** las notas que suenan terminan
   con un fundido corto sin chasquido y las notas siguientes usan el sample nuevo.
6. **Dado** que no hay ningún sample cargado, **cuando** toco una nota, **entonces** no suena nada y el panel
   indica que falta cargar un sample.

---

### Historia 2 - Archivos inválidos o peligrosos no rompen nada (Prioridad: P1)

Quiero que un archivo dañado, demasiado grande o en un formato que no se admite se rechace con un mensaje
claro, y que el instrumento siga funcionando con el sample que tenía.

**Por qué esta prioridad**: el archivo viene del usuario o de internet; es entrada no confiable. Un fallo
aquí puede colgar la app o el DAW entero.

**Prueba independiente**: un conjunto de archivos de prueba (truncado, cabecera falsa, tamaño declarado
enorme, 0 frames, demasiado largo, formato no admitido, archivo que no es audio, datos no finitos) se carga
uno a uno; cada uno se rechaza y el sample anterior sigue sonando igual.

**Escenarios de aceptación**:

1. **Dado** un archivo que no es WAV o cuya cabecera es inválida, **cuando** lo cargo, **entonces** se rechaza
   con un mensaje en español que dice por qué, y el sample anterior no cambia.
2. **Dado** un WAV más largo que la duración máxima o más grande que el tamaño máximo, **entonces** se rechaza
   antes de leer los datos de audio completos.
3. **Dado** un WAV cuya cabecera declara más datos de los que contiene, **entonces** se rechaza sin colgar la
   app y sin reservar la memoria declarada.
4. **Dado** un WAV de coma flotante con valores no finitos, **entonces** se rechaza.
5. **Dado** cualquier archivo, válido o no, **cuando** lo cargo durante la reproducción, **entonces** el audio
   no se corta (0 xruns causados por la carga).

---

### Historia 3 - Dar forma al sonido (Prioridad: P1)

Quiero ajustar el inicio y el final del sample, la envolvente de amplitud, el filtro y los efectos, con los
mismos controles que ya conozco de Sinte.

**Por qué esta prioridad**: un sample sin forma suena igual que el archivo; con envolvente y filtro se
convierte en un instrumento.

**Prueba independiente**: con un sample de ruido blanco, se baja el CUTOFF del filtro paso bajo y se mide
que la energía por encima del corte cae; se sube START y se comprueba que la nota empieza en ese punto.

**Escenarios de aceptación**:

1. **Dado** START al 25 %, **cuando** toco una nota, **entonces** la reproducción empieza en el 25 % del sample.
2. **Dado** END al 50 % en modo one-shot, **entonces** la nota termina al llegar al 50 % del sample, con un
   fundido corto, aunque la tecla siga pulsada.
3. **Dado** ATTACK, DECAY, SUSTAIN y RELEASE, **entonces** la amplitud sigue la envolvente igual que en Sinte.
4. **Dado** el filtro y los efectos (delay, reverb, chorus), **entonces** se comportan igual que en Sinte con
   los mismos valores.
5. **Dado** cualquier cambio de un control continuo mientras suena, **entonces** no se oye ninguna
   discontinuidad.

---

### Historia 4 - Notas sostenidas con loop (Prioridad: P1)

Quiero marcar un tramo del sample como loop para que una nota larga (por ejemplo, un pad o una cuerda) se
mantenga mientras pulso la tecla.

**Por qué esta prioridad**: sin loop, solo se pueden tocar sonidos cortos.

**Prueba independiente**: con un sample de 1 s y loop entre 40 % y 60 %, se mantiene una nota 5 s y se
mide que suena todo el tiempo y que en cada vuelta del loop no hay chasquido.

**Escenarios de aceptación**:

1. **Dado** el modo LOOP con LOOP START y LOOP END, **cuando** mantengo una nota, **entonces** al llegar a
   LOOP END la reproducción vuelve a LOOP START y repite el tramo mientras dure la nota.
2. **Dado** un CROSSFADE mayor que 0, **entonces** cada vuelta del loop mezcla el final con el inicio del tramo
   y no hay saltos audibles en la forma de onda.
3. **Dado** que suelto la tecla, **entonces** el loop sigue mientras dura el release y luego termina.
4. **Dado** puntos de loop incoherentes (LOOP END antes de LOOP START, tramo más corto que el crossfade o fuera
   de START–END), **entonces** el instrumento los corrige a la combinación válida más cercana y sigue sonando.
5. **Dado** el modo ONE-SHOT, **entonces** la nota suena de START a END una sola vez, sin depender de cuánto
   tiempo se mantenga la tecla (salvo que la envolvente la cierre antes).

---

### Historia 5 - Tocar acordes y con dinámica (Prioridad: P1)

Quiero tocar varias notas a la vez y que la fuerza con la que toco cambie el volumen.

**Por qué esta prioridad**: un piano o un pad sampleado sin acordes ni dinámica no sirve para tocar.

**Prueba independiente**: se envían 12 notas a la vez y se comprueba que suenan las más recientes sin
chasquidos; se envía la misma nota con velocidades 1, 64 y 127 y se mide el pico.

**Escenarios de aceptación**:

1. **Dado** 8 notas o menos a la vez, **entonces** suenan todas.
2. **Dado** más notas que voces, **entonces** la nota nueva toma la voz más antigua con un fundido corto
   (robo de voces), sin chasquido.
3. **Dado** dos notas con velocidades v1 < v2 y VELOCITY > 0, **entonces** el pico de la segunda es mayor.
4. **Dado** VELOCITY a 0 %, **entonces** todas las notas suenan al mismo nivel.
5. **Dado** la misma nota repetida mientras la anterior suena, **entonces** la nueva empieza desde START.
6. **Dado** cualquier combinación de notas, velocidades y parámetros válidos, **entonces** la salida no supera
   el rango nominal.

---

### Historia 6 - Render offline determinista (Prioridad: P1)

Quiero renderizar notas a un WAV desde la línea de comandos, y que el mismo comando dé siempre el mismo
archivo.

**Por qué esta prioridad**: es la validación sin dispositivo de audio de todo lo anterior.

**Prueba independiente**: ejecutar dos veces `sinte-sampler render` con los mismos argumentos y comparar los
archivos byte a byte.

**Escenarios de aceptación**:

1. **Dado** un sample (o un preset) y una nota, **cuando** renderizo, **entonces** el WAV contiene la nota con
   la duración y la cola pedidas.
2. **Dado** el mismo comando ejecutado dos veces, **entonces** los dos archivos son idénticos.
3. **Dado** un sample inválido, un preset inexistente o un valor fuera de rango, **entonces** el comando falla
   con un mensaje claro en español y no escribe ningún archivo.

---

### Historia 7 - Usarlo dentro del DAW (Prioridad: P2)

Quiero usar Sinte Sampler como plugin CLAP o VST3, automatizar sus parámetros y que el proyecto del DAW
recuerde el sample y el sonido al volver a abrirlo.

**Por qué esta prioridad**: la app suelta ya permite tocar y renderizar; el plugin multiplica su uso.

**Prueba independiente**: un anfitrión de pruebas carga el plugin, carga un sample, cambia parámetros,
guarda el estado, crea una instancia nueva, restaura el estado y renderiza: el resultado es idéntico.

**Escenarios de aceptación**:

1. **Dado** el plugin con un sample cargado, **cuando** el DAW guarda y vuelve a abrir el proyecto,
   **entonces** el instrumento suena igual que antes, siempre que el archivo del sample siga en la misma
   ruta (el estado guarda la ruta, no el audio).
2. **Dado** un proyecto cuyo sample ya no se puede recuperar, **cuando** se abre, **entonces** el resto del
   sonido se restaura, el instrumento queda en silencio y el panel muestra qué sample falta.
3. **Dado** cualquier parámetro de sonido, **entonces** el DAW lo puede automatizar con su unidad.
4. **Dado** un estado inválido, **entonces** se rechaza sin cambiar nada.

---

### Historia 8 - Guardar y cargar presets (Prioridad: P2)

Quiero guardar mis instrumentos (sample + ajustes) con un nombre y tener algunos de fábrica para empezar.

**Por qué esta prioridad**: sin presets, cada sesión empieza de cero; se puede tocar sin ellos.

**Prueba independiente**: guardar un preset, cambiar todo, cargarlo y comparar todos los valores.

**Escenarios de aceptación**:

1. **Dado** un sonido ajustado, **cuando** pulso SAVE y le doy un nombre, **entonces** el preset aparece en la
   barra PRESET y al cargarlo recupera el sample y todos los valores.
2. **Dado** un preset de otro instrumento (Sinte o Sinte Drums), **entonces** Sinte Sampler lo rechaza.
3. **Dado** un preset cuyo sample no se encuentra, **entonces** se cargan los ajustes y el panel indica qué
   sample falta.
4. **Dado** la primera ejecución, **entonces** hay al menos 4 presets de fábrica que suenan sin descargar nada.

---

### Historia 9 - Una pista SAMPLER en el Studio (Prioridad: P3)

Quiero añadir pistas SAMPLER en Sinte Studio, grabar en ellas y mezclarlas como las pistas SINTE y DRUMS.

**Por qué esta prioridad**: amplía el estudio, pero el sampler ya es útil por sí solo.

**Prueba independiente**: se añade una pista SAMPLER, se carga un sample desde su panel EDIT, se graba un
clip, se guarda el proyecto, se reabre y se renderiza: suena igual.

**Escenarios de aceptación**:

1. **Dado** un proyecto del Studio, **cuando** añado una pista SAMPLER, **entonces** se comporta como las otras
   pistas (selección, grabación, clips, MUTE, SOLO, LEVEL, PAN).
2. **Dado** un proyecto con pistas SAMPLER, **cuando** lo guardo y lo reabro, **entonces** cada pista recupera su
   sample (por su ruta) y su sonido, con la misma regla que el plugin.
3. **Dado** `sinte-studio render` de ese proyecto, **entonces** el resultado es determinista.
4. **Dado** un proyecto antiguo sin pistas SAMPLER, **entonces** se abre igual que antes.

---

### Casos límite

- Sample muy corto (pocos frames) tocado varias octavas por encima: termina sin leer fuera del sample y sin
  chasquido.
- Nota tocada muchas octavas por debajo de la raíz: la reproducción es muy lenta pero sigue siendo correcta
  y termina cuando acaba el sample o la envolvente.
- START igual o posterior a END: se corrige a una distancia mínima válida.
- Sample estéreo: se conserva la imagen estéreo; sample mono: suena igual en los dos canales y luego se
  aplica PAN.
- Sample a 8 kHz o a 192 kHz con el dispositivo a 48 kHz: el tono y la duración son los originales.
- Sample con DC o con picos a 0 dBFS: no hay saturación digital en la salida (limitador final).
- Cambio de LOOP START/LOOP END mientras una nota está en el loop: el cambio se aplica sin chasquido.
- Archivo que cambia en disco después de cargarlo: no afecta al sonido (el audio ya está en memoria).
- Varias cargas seguidas muy rápidas: gana la última; ninguna se queda a medias ni deja memoria sin liberar.
- El DAW cambia la frecuencia de muestreo: el sample sigue sonando con su tono correcto sin volver a cargarlo
  desde disco.
- Ruta con caracteres no ASCII o en una unidad de red: se carga si es legible; si no, error claro.

## Requisitos *(obligatorio)*

### Requisitos funcionales

**Producto**

- **FR-1401**: Sinte Sampler es un instrumento aparte: aplicación suelta `sinte-sampler` y plugin
  «Sinte Sampler» (CLAP y VST3), con identificador propio. Reutiliza la envolvente, el filtro, los efectos,
  el sistema de diseño, la entrada MIDI y de audio y la biblioteca de presets de Sinte, y cumple el mismo
  contrato de instrumento que Sinte y Sinte Drums. No cambia el comportamiento de los otros instrumentos.

**Carga del sample**

- **FR-1410**: El instrumento tiene como mucho un sample cargado a la vez.
- **FR-1411**: Formatos admitidos: WAV PCM entero de 16, 24 o 32 bits y WAV de coma flotante de 32 bits,
  mono o estéreo, con una frecuencia de muestreo entre 8 kHz y 192 kHz. Todo lo demás se rechaza.
- **FR-1412**: Límites: duración máxima de 60 s y tamaño de archivo máximo de 64 MiB. Un archivo que supera
  cualquiera de los dos, o cuya cabecera lo declara, se rechaza antes de leer sus datos de audio.
- **FR-1413**: El archivo se valida como entrada no confiable: cabecera coherente, tamaños declarados que
  no superan el tamaño real, al menos 1 frame, valores finitos. Un archivo inválido se rechaza con un
  mensaje en español que dice el motivo, y el sample anterior sigue cargado.
- **FR-1414**: La lectura y preparación del sample ocurren fuera del proceso de audio. Cargar, sustituir o
  descargar un sample nunca causa cortes de audio, ni en la app ni en el plugin.
- **FR-1415**: Al sustituir el sample, las voces que suenan terminan con un fundido de declick y las notas
  nuevas usan el sample nuevo. El sample anterior se libera fuera del proceso de audio.
- **FR-1416**: El sample se guarda completo en memoria al cargarlo; no se lee del disco durante la
  reproducción.
- **FR-1417**: Se puede cargar un sample arrastrando y soltando un archivo en la ventana y también con un
  botón LOAD que abre un diálogo de archivo. El panel muestra el nombre del sample, su duración, sus
  canales y su frecuencia de muestreo.

**Reproducción**

- **FR-1420**: ROOT (nota raíz, 0–127, por defecto 60): la nota que reproduce el sample a su velocidad
  original. TRANSPOSE (−24 a +24 semitonos) y FINE (−100 a +100 cents) desplazan el tono de todas las notas.
- **FR-1421**: Cada semitono por encima o por debajo de la raíz multiplica o divide la velocidad de
  reproducción por 2^(1/12). La relación entre la frecuencia de muestreo del sample y la del dispositivo se
  compensa siempre.
- **FR-1422**: Entre muestras del sample se interpola linealmente. La lectura nunca sale de los límites del
  sample.
- **FR-1423**: START y END (0–100 % del sample) marcan el tramo que se reproduce; END siempre queda después de
  START a una distancia mínima.
- **FR-1424**: MODE elige entre ONE-SHOT y LOOP.
  - ONE-SHOT: la nota suena de START a END una vez y termina con un fundido de declick al llegar a END.
  - LOOP: la nota suena desde START y, al llegar a LOOP END, vuelve a LOOP START mientras dure la nota y su
    release.
- **FR-1425**: LOOP START y LOOP END (0–100 %) quedan siempre dentro de START–END y con LOOP END después de
  LOOP START. CROSSFADE (0–100 % del tramo de loop, como mucho la mitad del tramo) mezcla el final del tramo
  con su inicio en cada vuelta. Valores incoherentes se corrigen a la combinación válida más cercana.
- **FR-1426**: Envolvente de amplitud ADSR con los mismos rangos y la misma forma que la de Sinte.
- **FR-1427**: Filtro con los mismos tipos, rangos y envolvente de filtro que Sinte.
- **FR-1428**: Efectos de salida (chorus, delay, reverb) con los mismos parámetros que Sinte.
- **FR-1429**: VOLUME y PAN de salida, y un limitador final que mantiene la señal dentro del rango nominal
  para cualquier combinación de parámetros, notas y velocidades.
- **FR-1430**: Todos los controles continuos se suavizan; ningún cambio produce discontinuidades audibles.

**Polifonía y entradas**

- **FR-1440**: Hasta 8 voces a la vez (el mismo máximo que Sinte). Cuando no hay voces libres, la nota nueva
  roba la voz más antigua con un fundido de declick.
- **FR-1441**: Una nota repetida que ya suena empieza una reproducción nueva desde START.
- **FR-1442**: Las notas MIDI de cualquier canal (omni) tocan el instrumento. La velocidad 1–127 escala el
  nivel según VELOCITY (0–100 %: 0 % = nivel fijo, 100 % = rango completo). La velocidad 0 equivale a Note Off.
- **FR-1443**: En la app suelta, el teclado del ordenador y el teclado en pantalla tocan notas igual que en
  Sinte.
- **FR-1444**: Toda entrada externa (MIDI, teclado, CLI, preset, estado y parámetros del anfitrión, archivo
  de audio, ruta) se valida en la frontera: los valores no finitos se rechazan, los fuera de rango se saturan
  y los datos mal formados se ignoran o se rechazan con un error.

**Interfaz**

- **FR-1450**: El panel usa el tema, la rejilla y los widgets de Sinte y sigue el flujo de señal:
  SAMPLE (LOAD, nombre e información, vista de la forma de onda) → PLAYBACK (ROOT, TRANSPOSE, FINE, START,
  END, MODE, LOOP START, LOOP END, CROSSFADE) → AMP (ADSR, VELOCITY) → FILTER → EFFECTS → OUTPUT (VOLUME,
  PAN y medidor estéreo).
- **FR-1451**: La vista de la forma de onda muestra el sample y las marcas de START, END, LOOP START y
  LOOP END. En esta spec la vista solo muestra; las marcas se mueven con sus controles. Si el plan necesita
  un widget nuevo para la vista, lo justifica.
- **FR-1452**: Cada control muestra su valor con unidad y sigue la interacción común de Sinte. Cada
  parámetro tiene exactamente un control, ninguno se solapa y su zona interactiva mide al menos 24 × 24
  unidades de diseño.
- **FR-1453**: Los errores de carga se muestran en el panel, en español, sin ventanas modales que bloqueen el
  audio, y desaparecen al cargar un sample válido.
- **FR-1454**: En el plugin, el editor incrusta el mismo panel con el botón LOAD. Arrastrar y soltar queda
  fuera del plugin en esta spec: la librería del editor no entrega los archivos soltados (plan, research R8).

**Presets, estado y plugin**

- **FR-1460**: Un preset de Sinte Sampler guarda todos los parámetros de sonido y la referencia al sample, en
  JSON legible, con el mismo límite de tamaño (64 KiB) y la misma validación que los presets de Sinte. Se
  identifica como preset de Sinte Sampler, y los otros instrumentos lo rechazan, igual que Sinte Sampler
  rechaza los suyos.
- **FR-1461**: Presets de usuario en el mismo directorio de presets que Sinte, en una subcarpeta propia,
  con la misma barra PRESET (◀ ▶, desplegable, SAVE y `*` con cambios). Al menos 4 presets de fábrica, con
  samples que se distribuyen con la aplicación.
- **FR-1462**: El estado del plugin y de una pista SAMPLER del Studio guarda todos los parámetros y la
  **ruta** del sample, nunca una copia del audio; así cabe en el mismo límite de 64 KiB que el resto de
  estados y presets. Al restaurar, el sample se vuelve a cargar desde esa ruta con la misma validación
  que una carga manual (FR-1413). Un estado inválido se rechaza sin cambiar nada.
- **FR-1463**: Si el sample de un preset, estado o proyecto no se encuentra o ya no es válido, se aplican
  los demás ajustes, el instrumento queda en silencio y el panel muestra qué sample falta.
- **FR-1464**: En el plugin, todos los parámetros de sonido se exponen automatizables con su unidad e
  identificadores estables. El sample no es un parámetro: viaja en el estado.

**Studio**

- **FR-1470**: Sinte Studio admite un tipo de pista SAMPLER con el motor de Sinte Sampler, con las mismas
  funciones que las pistas SINTE (EDIT del sonido, grabación, clips, mezcla) y el mismo número máximo de
  pistas del proyecto. Los proyectos existentes se abren igual que antes.

**CLI y observabilidad**

- **FR-1480**: `sinte-sampler render (--sample <archivo.wav> | --preset <nombre>) [--note N] [--velocity V]
  [--duration <s>] [--tail <s>] [--sample-rate] salida.wav`, con los mismos límites de duración y las mismas
  frecuencias de muestreo de salida que `sinte render` (44,1 / 48 / 88,2 / 96 kHz).
- **FR-1481**: `sinte-sampler presets` lista los presets disponibles.
- **FR-1482**: Mismos logs estructurados y métricas que Sinte (carga DSP, xruns, eventos descartados, nivel),
  más eventos con nombre estable para «sample cargado» y «sample rechazado» (con el motivo, sin el contenido
  del archivo).

### Entidades clave

- **Sample**: audio cargado de un archivo; tiene nombre, ruta de origen, canales (1 o 2), frecuencia de
  muestreo, número de frames y los datos de audio ya validados.
- **Región de reproducción**: START, END, MODE, LOOP START, LOOP END y CROSSFADE sobre un sample.
- **Voz**: una nota sonando; tiene su nota, velocidad, posición en el sample, envolventes y filtro.
- **Instrumento (preset)**: referencia al sample + región + tono + envolvente + filtro + efectos + salida,
  con nombre.
- **Estado del plugin / pista SAMPLER**: preset (parámetros + ruta del sample).

## Criterios de éxito *(obligatorio)*

### Resultados medibles

- **SC-1401**: Con la nota raíz, la salida reproduce el sample sin cambio de tono ni duración (error de tono
  < 1 cent). Una octava arriba o abajo, la frecuencia medida es el doble o la mitad con error < 1 cent, sea
  cual sea la frecuencia de muestreo del sample.
- **SC-1402**: El 100 % de los archivos de un conjunto de prueba de archivos inválidos y maliciosos se rechaza
  con un mensaje claro, sin cierres inesperados, sin consumo de memoria por encima del límite y sin cambiar
  el sample cargado.
- **SC-1403**: Cargar y sustituir samples 100 veces seguidas durante la reproducción produce 0 xruns
  atribuibles a la carga.
- **SC-1404**: Un sample de 60 s (el máximo) está listo para tocar en menos de 1 s desde que se suelta en la
  ventana, en un equipo de referencia.
- **SC-1405**: En 10 s de nota sostenida en LOOP con CROSSFADE > 0, no hay ningún salto de muestra a muestra
  mayor que el que tiene el propio sample en su interior.
- **SC-1406**: Para cualquier combinación válida de parámetros, notas y velocidades, la salida es siempre un
  número finito dentro del rango nominal.
- **SC-1407**: Dos renders con los mismos argumentos producen archivos idénticos byte a byte.
- **SC-1408**: Tocar 8 voces a la vez con el sample más largo admitido no produce cortes (0 xruns causados por
  el instrumento) y cuesta menos carga DSP que Sinte con 8 voces.
- **SC-1409**: Guardar y volver a cargar un preset o un estado recupera el 100 % de los valores y el mismo
  sample.
- **SC-1410**: Una persona que conoce samplers carga un sonido y toca una melodía en menos de 1 minuto desde
  que abre la app, sin leer documentación.
- **SC-1411**: Sinte, Sinte Drums y Sinte Studio se comportan igual que antes: sus pruebas existentes siguen en
  verde sin modificarse (salvo las del Studio que se amplían para el tipo SAMPLER).

## Supuestos

- La relación de velocidad usa temperamento igual (12 semitonos por octava); no hay escalas alternativas.
- El sample se convierte una vez al cargarlo a la forma interna del motor. Si su frecuencia de muestreo es
  distinta de la del dispositivo, la diferencia se compensa al reproducir (con la misma interpolación lineal),
  no con un remuestreo previo de alta calidad.
- Sin pitch bend ni modulación por LFO del tono en esta spec, salvo que el plan pueda reutilizar sin coste el
  LFO de Sinte; si lo hace, lo declara.
- Los samples de fábrica son propios del proyecto (generados con Sinte o Sinte Drums o grabados por el
  equipo), con la misma licencia que el código, para no depender de terceros.
- La ruta del último sample se recuerda en la app suelta entre sesiones como parte del preset activo.
- Los tests de tono, loop, seguridad de carga y proceso de audio se hacen con render offline y con un
  anfitrión de pruebas en proceso, como en las specs 001 y 008.
- Lo que sigue siendo responsabilidad del plan (`plan.md`): crates, tipos (incluida la representación de la
  posición en el sample), hilos, colas, cómo se entrega y se libera el sample sin tocar el proceso de audio,
  la dependencia para el diálogo de archivo y la justificación de widgets nuevos.

## Fuera de alcance

Varios samples por instrumento (zonas, mapas de teclado, capas de velocity, round robin); importar SFZ,
SF2 u otros formatos de instrumento; formatos de audio distintos de WAV (AIFF, FLAC, MP3, OGG);
time-stretch y pitch-shift independientes del tiempo; streaming desde disco y samples de más de 60 s;
grabar samples desde una entrada de audio; editar el sample (cortar, normalizar, invertir) y mover marcas
arrastrándolas sobre la forma de onda; interpolación de mayor orden; reproducción en reversa; modulación
avanzada (matriz de modulación); slicing y detección de transitorios; AU y LV2.
