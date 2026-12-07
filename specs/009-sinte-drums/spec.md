# Feature Specification: Caja de ritmos sintetizada «Sinte Drums» (009)

**Feature**: `009-sinte-drums` · **Creada**: 2026-11-15 · **Estado**: borrador

**Entrada**: descripción del usuario en [docs/prompt-caja-de-ritmos.md](../../docs/prompt-caja-de-ritmos.md)
(historias US1–US8, decisiones D1–D4).

## Contexto

Sinte ya suena bien y vive dentro del DAW, pero no tiene ritmo. Sinte Drums es un instrumento
nuevo y aparte (D1). Es una caja de ritmos de síntesis pura: no usa samples, y cada sonido se genera
con los mismos bloques de síntesis que ya usa Sinte. Tiene un secuenciador de pasos exacto a la muestra
y un panel con el mismo sistema de diseño. La filosofía es la misma: pocas cosas, bien hechas y
comprobadas.

Esta spec no enmienda la constitución (v1.2.0). Sinte, tanto la aplicación como el plugin, no cambia
de comportamiento.

## Clarifications

### Session 2026-11-15

- Q: Dentro del DAW, ¿el secuenciador suena siempre que el DAW está en play, o se puede apagar para usar
  solo clips MIDI? → A: Botón SEQ ON/OFF; encendido, el patrón sigue al transporte; apagado, la caja solo
  suena con notas MIDI. Empieza apagado en el plugin y encendido en la app suelta.
- Q: Dentro del DAW, ¿cómo se cambia de patrón a lo largo de una canción? → A: Con notas MIDI en una zona
  baja (una nota por patrón, C0–D#1) y, además, automatizando el parámetro PATTERN.
- Q: ¿Se pueden borrar y copiar patrones desde el panel? → A: Sí: CLEAR vacía el patrón actual y
  COPY → PASTE lo copia en otro. Sin deshacer.

## Escenarios de usuario y pruebas *(obligatorio)*

### Historia 1 - Programar un patrón y oírlo en bucle (Prioridad: P1)

Como músico, quiero marcar pasos en una rejilla de 16 pasos × 8 instrumentos, pulsar PLAY y oír el
patrón en bucle al tempo que elija.

**Por qué esta prioridad**: es la caja de ritmos mínima; sin esto no hay producto.

**Prueba independiente**: se abre la app, se marcan kick en 1-5-9-13 y hat en los pares, se pulsa PLAY
y suena el ritmo; un render offline del mismo patrón muestra cada golpe en su frame calculado.

**Escenarios de aceptación**:

1. **Dado** un patrón con kick en los pasos 1, 5, 9 y 13 a 120 BPM y 48 kHz, **cuando** pulso PLAY,
   **entonces** cada golpe empieza exactamente en el frame `(paso − 1) × 6000` (una semicorchea = 6000 frames)
   y el paso 1 suena en el primer frame tras el PLAY.
2. **Dado** el patrón sonando, **cuando** pasan 10 minutos, **entonces** el error acumulado es 0 frames.
3. **Dado** el patrón sonando, **cuando** pulso STOP, **entonces** no se disparan más golpes y las colas
   de los golpes ya sonando terminan de forma natural.
4. **Dado** el patrón sonando, **cuando** activo o desactivo un paso, **entonces** el cambio se oye en la
   siguiente pasada por ese paso sin cortar el sonido.
5. **Dado** el patrón 1 con pasos marcados, **cuando** pulso COPY, elijo el patrón 2 y pulso PASTE,
   **entonces** el patrón 2 es idéntico al 1; **cuando** pulso CLEAR, **entonces** el patrón 2 queda vacío
   y el 1 no cambia.

---

### Historia 2 - Dar forma a cada instrumento (Prioridad: P1)

Quiero ajustar afinación, caída, carácter, nivel y panorama de cada instrumento mientras suena, sin
clics ni escalones audibles.

**Por qué esta prioridad**: un kit sin ajuste solo sirve para un estilo; dar forma al sonido es la
razón de que sea síntesis.

**Prueba independiente**: con un único instrumento sonando en bucle, girar cada control de un extremo
a otro y comprobar que el sonido cambia en su sentido y que no aparecen discontinuidades.

**Escenarios de aceptación**:

1. **Dado** el KICK sonando, **cuando** subo TUNE, **entonces** el tono del golpe sube.
2. **Dado** cualquier instrumento, **cuando** subo DECAY, **entonces** el golpe dura más.
3. **Dado** un instrumento sonando, **cuando** muevo cualquier control durante un golpe, **entonces** no
   hay saltos bruscos en la señal (zipper noise).
4. **Dado** el OPEN HAT sonando, **cuando** suena el CLOSED HAT, **entonces** el abierto se corta (choke)
   con un fundido corto, sin clic.

---

### Historia 3 - Acentos y swing (Prioridad: P1)

Quiero marcar pasos con acento y aplicar SWING global para que el patrón no suene mecánico.

**Por qué esta prioridad**: sin dinámica ni groove, el resultado no se puede usar musicalmente.

**Prueba independiente**: render offline de un hat en las 16 semicorcheas con acentos alternos y swing
al 66 %, midiendo picos y posiciones.

**Escenarios de aceptación**:

1. **Dado** un paso en estado *acento* y ACCENT > 0, **cuando** suena, **entonces** es más fuerte que un
   paso *normal* del mismo instrumento.
2. **Dado** SWING = 50 %, **cuando** suena el patrón, **entonces** todas las semicorcheas están equiespaciadas.
3. **Dado** SWING = S %, **cuando** suena el patrón, **entonces** cada semicorchea par (2, 4, 6…) se retrasa
   de forma que la pareja impar+par ocupa el mismo tiempo, y la impar dura S % de la pareja. Las impares no
   se mueven.

---

### Historia 4 - Render offline determinista (Prioridad: P1)

Quiero exportar un patrón a WAV desde la línea de comandos, y que el mismo patrón con los mismos
parámetros dé siempre el mismo archivo.

**Por qué esta prioridad**: es la validación sin dispositivo de audio de todo lo demás, y la forma de
compartir un ritmo.

**Prueba independiente**: ejecutar dos veces `sinte-drums render` con los mismos argumentos y comparar
los archivos byte a byte.

**Escenarios de aceptación**:

1. **Dado** un preset y `--bars 4`, **cuando** renderizo, **entonces** el WAV dura 4 compases al tempo del
   preset más la cola pedida.
2. **Dado** el mismo comando ejecutado dos veces, **entonces** los dos archivos son idénticos.
3. **Dado** `--tempo`, `--swing` o `--pattern`, **entonces** sustituyen a los valores del preset solo en
   ese render.
4. **Dado** un valor fuera de rango (tempo, swing, patrón, compases que superen la duración máxima,
   frecuencia de muestreo no admitida), **entonces** el comando falla con un mensaje claro en español
   y no escribe ningún archivo.

---

### Historia 5 - Tocar desde el DAW, siguiendo su tempo y su transporte (Prioridad: P1)

Dentro del DAW, quiero que el secuenciador siga el tempo y el transporte del anfitrión (D4).

**Por qué esta prioridad**: sin esto, usar la caja dentro de un DAW es incómodo y el ritmo se descuadra.

**Prueba independiente**: un anfitrión de pruebas a 95 BPM arranca en el compás 3, cambia el tempo a mitad
y salta hacia atrás; se mide dónde cae cada golpe.

**Escenarios de aceptación**:

1. **Dado** el DAW a 95 BPM, **cuando** pulso play en el compás 3, **entonces** los golpes caen alineados
   con la rejilla del compás 3 (paso 1 en el primer tiempo del compás).
2. **Dado** el DAW reproduciendo, **cuando** cambia el tempo, **entonces** los golpes siguientes caen en la
   posición que marca el nuevo tempo.
3. **Dado** el DAW en bucle, **cuando** el transporte salta al inicio del bucle, **entonces** el
   secuenciador salta con él al paso correspondiente.
4. **Dado** el DAW parado, **entonces** el secuenciador no dispara golpes, pero las notas MIDI que llegan
   siguen sonando.
5. **Dado** SEQ en OFF y el DAW reproduciendo, **entonces** el secuenciador no dispara golpes y solo suenan
   las notas MIDI de los clips.
6. **Dado** una instancia nueva del plugin, **entonces** SEQ empieza en OFF.
7. **Dado** un anfitrión que no informa de tempo ni de transporte, **entonces** la caja usa su propio
   TEMPO y su PLAY/STOP, como en la app suelta.

---

### Historia 6 - La fuerza del golpe se oye (Prioridad: P1)

Quiero que la velocidad con la que toco un pad MIDI cambie el nivel del golpe (D3).

**Por qué esta prioridad**: tocar percusión en directo sin dinámica suena plano.

**Prueba independiente**: enviar el mismo instrumento con velocidades 1, 32, 64, 100 y 127 y medir el pico.

**Escenarios de aceptación**:

1. **Dado** dos golpes con velocidades v1 < v2, **entonces** el pico del segundo es mayor que el del primero.
2. **Dado** velocidad 0, **entonces** se trata como Note Off y no se dispara nada.
3. **Dado** velocidad 127 en un paso con acento al máximo y todos los instrumentos a la vez,
   **entonces** la salida no supera el rango nominal.

---

### Historia 7 - Guardar kits y patrones (Prioridad: P2)

Quiero guardar el kit completo (sonido de los 8 instrumentos y mezcla) junto con su banco de patrones
como un preset legible, y cargarlo después en la app o en el plugin.

**Por qué esta prioridad**: sin guardar, se pierde el trabajo; pero la caja ya es usable sin ello.

**Prueba independiente**: guardar, cerrar, volver a abrir y comparar que todos los valores y pasos son iguales.

**Escenarios de aceptación**:

1. **Dado** un kit modificado, **cuando** pulso SAVE y le doy nombre, **entonces** aparece en la lista
   y al cargarlo recupera exactamente sonido, mezcla, tempo, swing, acento y los 16 patrones.
2. **Dado** un archivo de preset dañado, demasiado grande o de otro instrumento (p. ej. un preset de
   Sinte), **cuando** intento cargarlo, **entonces** se rechaza con un aviso y no cambia nada.
3. **Dado** un proyecto del DAW con Sinte Drums, **cuando** lo reabro, **entonces** cada instancia
   recupera su kit y sus patrones.
4. Hay al menos 4 kits de fábrica que cubren estilos distintos.

---

### Historia 8 - Disparar instrumentos a mano (Prioridad: P2)

Quiero disparar los instrumentos con pads MIDI (mapa General MIDI de percusión) y con el teclado del
ordenador, además del secuenciador.

**Por qué esta prioridad**: permite tocar encima del patrón y usar controladores existentes.

**Prueba independiente**: enviar las notas del mapa y pulsar las teclas, y comprobar qué instrumento suena.

**Escenarios de aceptación**:

1. **Dado** la nota MIDI 36, **entonces** suena el KICK; el resto según la tabla de FR-920.
2. **Dado** una nota fuera de la tabla y fuera de la zona de patrones, **entonces** se ignora.
3. **Dado** el patrón 1 sonando dentro del DAW, **cuando** llega la nota 13 (C#0) a mitad de compás,
   **entonces** el patrón 2 empieza en el siguiente compás.
4. **Dado** la app suelta, **cuando** pulso una de las 8 teclas asignadas, **entonces** suena su
   instrumento; el panel muestra la tecla junto a cada instrumento.

---

### Casos límite

- Cambio de tempo, swing o patrón con el secuenciador en marcha: el patrón nuevo entra al terminar el
  compás en curso; tempo y swing se aplican a partir del siguiente paso.
- Varios golpes del mismo instrumento muy seguidos: el nuevo retoma la voz con un fundido corto.
- SWING al 75 % con tempo de 300 BPM: el orden de los pasos se mantiene y no se pierde ninguno.
- Golpe que cae justo en el borde de un bloque de audio: suena en su frame exacto.
- Varios SOLO activos: suenan todos los que tienen SOLO. MUTE de una pista con SOLO: no suena.
- Todos los pasos apagados: el secuenciador avanza en silencio y el indicador de paso se mueve.
- El DAW salta hacia atrás o hace bucle: no se disparan golpes duplicados ni se pierde el paso de llegada.
- El DAW cambia la frecuencia de muestreo: la temporización se recalcula sin reiniciar el kit.
- Preset con valores fuera de rango o no finitos: los fuera de rango se saturan y los no finitos
  invalidan el archivo.
- Se cierra el editor del plugin o se para el DAW: los golpes ya sonando terminan su cola.

## Requisitos *(obligatorio)*

### Requisitos funcionales

**Producto**

- **FR-901**: Sinte Drums es un instrumento aparte: aplicación suelta `sinte-drums` y plugin «Sinte Drums»
  (CLAP y VST3), con identificador propio distinto del de Sinte. Reutiliza los bloques de síntesis, el
  sistema de diseño y la biblioteca de presets de Sinte sin cambiar el comportamiento de este.

**Instrumentos**

- **FR-902**: Ocho instrumentos sintetizados, sin samples:

  | # | Instrumento | Sonido | Controles propios |
  |---|-------------|--------|-------------------|
  | 1 | KICK | seno con barrido de tono y caída de amplitud | TUNE, DECAY, PUNCH (profundidad del barrido), DRIVE |
  | 2 | SNARE | dos parciales de tono + ruido filtrado | TUNE, DECAY, SNAPPY (tono ↔ ruido), TONE |
  | 3 | CLAP | ráfagas repetidas de ruido paso banda + cola | DECAY, TONE, SPREAD (separación de las ráfagas) |
  | 4 | CLOSED HAT | ruido/metálico paso alto, corto | TUNE, DECAY, TONE |
  | 5 | OPEN HAT | ruido/metálico paso alto, largo | TUNE, DECAY, TONE |
  | 6 | LOW TOM | seno con barrido corto | TUNE, DECAY |
  | 7 | HIGH TOM | seno con barrido corto | TUNE, DECAY |
  | 8 | RIM SHOT | clic corto: parcial de tono + ráfaga de ruido muy breve | TUNE, DECAY, TONE |

- **FR-903**: Cada pista tiene además LEVEL, PAN, MUTE y SOLO.
- **FR-904**: Cada pista es monofónica: un golpe nuevo retoma su voz con un fundido de declick;
  nunca se crea otra voz.
- **FR-905**: El CLOSED HAT corta (choke) al OPEN HAT con un fundido corto.
- **FR-906**: Todos los controles continuos se suavizan; ningún cambio produce discontinuidades audibles.
- **FR-907**: Una salida general con VOLUME y un limitador final que mantiene la señal dentro del rango
  nominal para cualquier combinación de parámetros, velocidades y acentos.

**Secuenciador**

- **FR-910**: Un patrón activo de 16 pasos × 8 pistas; cada paso es *apagado*, *normal* o *acento*.
- **FR-911**: Banco fijo de 16 patrones. Elegir otro patrón con el secuenciador en marcha surte efecto al
  terminar el compás en curso; parado, surte efecto al instante.
- **FR-912**: TEMPO 40–300 BPM (paso = semicorchea), SWING 50–75 %, ACCENT 0–100 %.
- **FR-913**: SWING retrasa las semicorcheas pares según la Historia 3; con 50 % no hay retraso.
- **FR-914**: PLAY empieza en el paso 1 y su primer golpe suena en el primer frame tras la orden;
  STOP detiene el disparo de golpes sin cortar las colas.
- **FR-915**: Cada golpe empieza exactamente en el frame que resulta de tempo, swing, posición de inicio y
  frecuencia de muestreo, sin deriva acumulada.
- **FR-916**: Con transporte del anfitrión disponible (plugin), el tempo, play/stop y la posición los marca
  el anfitrión, incluidos cambios de tempo y saltos; el paso 1 coincide con el primer tiempo de cada compás.
  Sin esa información, se usan TEMPO y PLAY/STOP propios.
- **FR-918**: Un control SEQ ON/OFF decide si el secuenciador dispara golpes. Con OFF, la caja solo suena
  con notas MIDI y teclado; el indicador de paso se detiene. Valor inicial: OFF en una instancia nueva del
  plugin y ON en la app suelta. SEQ se guarda en el estado del proyecto, pero no forma parte del preset:
  cargar un kit no lo cambia.
- **FR-917**: Los pasos del secuenciador disparan con una velocidad fija *normal*; ACCENT sube el nivel de
  los pasos con acento.

**Entradas**

- **FR-920**: Las notas MIDI de cualquier canal disparan los instrumentos según el mapa General MIDI:
  36 KICK, 38 SNARE, 39 CLAP, 42 CLOSED HAT, 46 OPEN HAT, 45 LOW TOM, 50 HIGH TOM y 37 RIM SHOT.
  Las demás notas se ignoran, salvo las de FR-924.
- **FR-924**: Las notas MIDI 12–27 (C0–D#1, con C4 = 60) eligen los patrones 1–16 y no disparan sonido.
  El cambio sigue la regla de FR-911 (al final del compás si suena; al instante si está parado), funciona
  con SEQ en ON u OFF y su velocidad no importa. El parámetro PATTERN (1–16) es automatizable y sigue la
  misma regla; si en el mismo bloque llegan nota y automatización, gana la última en el tiempo.
- **FR-921**: La velocidad MIDI 1–127 escala el nivel del golpe; el acento sube ese nivel (hasta +6 dB con ACCENT al 100 %); la velocidad 0
  equivale a Note Off. Note Off no corta el golpe (la caída la marca DECAY).
- **FR-922**: En la app suelta, 8 teclas del ordenador disparan los 8 instrumentos con la velocidad
  *normal*, y `espacio` hace PLAY/STOP. El panel muestra la tecla de cada instrumento.
- **FR-923**: Toda entrada externa (MIDI, teclado, CLI, preset, estado y parámetros del anfitrión) se
  valida en la frontera: los valores no finitos se rechazan, los fuera de rango se saturan y los datos
  mal formados se ignoran.

**Interfaz**

- **FR-930**: El panel usa el tema, la rejilla y los widgets de Sinte, y sigue el flujo de señal:
  SEQUENCER (SEQ, PLAY/STOP, TEMPO, SWING, ACCENT, patrón, CLEAR, COPY, PASTE) → INSTRUMENTS (una columna por pista) →
  MIX (LEVEL, PAN, MUTE, SOLO) → OUTPUT (VOLUME y medidor estéreo).
- **FR-931**: La rejilla de 16 × 8 pasos muestra el estado de cada paso y el paso en curso. Hacer clic en
  un paso cambia entre apagado → normal → acento → apagado. Si esto exige un widget nuevo, el plan lo
  justifica frente a reutilizar el botón o el control segmentado.
- **FR-932**: Cada control muestra su valor con unidad y sigue la interacción común (arrastre vertical,
  `Shift` = fino, rueda, doble clic o `Ctrl`/`Cmd` + clic = valor por defecto). Cada parámetro tiene
  exactamente un control, ninguno se solapa y su zona interactiva mide al menos 24 × 24 unidades de diseño.
- **FR-933**: En el plugin, el editor incrusta el mismo panel. Lo que el anfitrión marca (tempo, transporte)
  se muestra como tal y los controles TEMPO y PLAY/STOP indican que siguen al anfitrión.
- **FR-934**: La ventana solo se repinta rápido mientras algo se mueve, incluido el indicador de paso.
- **FR-935**: Botones CLEAR y COPY / PASTE.
  - CLEAR apaga los 128 pasos del patrón que se está editando.
  - COPY guarda una copia del patrón que se está editando, y PASTE la escribe sobre el patrón elegido en ese
    momento. PASTE sin un COPY previo no hace nada.
  - Con el secuenciador en marcha, el cambio se oye en la siguiente pasada por cada paso, sin cortar el sonido.
  - La copia no se guarda en el preset y no hay deshacer.

**Presets, estado y plugin**

- **FR-940**: Un preset de Sinte Drums guarda el sonido de los 8 instrumentos, la mezcla, TEMPO, SWING, ACCENT,
  VOLUME y los 16 patrones, en JSON legible, con el mismo límite de tamaño (64 KiB) y la misma validación
  que los presets de Sinte. Se identifica como preset de Sinte Drums, y cada instrumento rechaza los
  presets del otro.
- **FR-941**: Presets de usuario en el mismo directorio de presets que Sinte, en una subcarpeta propia. Barra
  PRESET con ◀ ▶, desplegable, SAVE y `*` cuando hay cambios. Al menos 4 kits de fábrica.
- **FR-942**: El estado del plugin en el proyecto es el JSON del kit (FR-940) más el valor de SEQ (FR-918),
  con el mismo límite de tamaño. Un estado inválido se rechaza sin cambiar nada.
- **FR-943**: En el plugin, todos los parámetros de sonido, mezcla y secuenciador se exponen automatizables
  con su unidad e identificadores estables. Los pasos del patrón no son parámetros: viajan en el estado.

**CLI y observabilidad**

- **FR-950**: `sinte-drums render [--preset <nombre>] [--pattern 1–16] [--bars N] [--tempo] [--swing]
  [--tail <s>] [--sample-rate] salida.wav`. La duración total respeta los mismos límites que `sinte render`
  (60 s de música + 30 s de cola, mismas frecuencias de muestreo: 44,1 / 48 / 88,2 / 96 kHz).
- **FR-951**: `sinte-drums presets` lista los kits disponibles.
- **FR-952**: Mismos logs estructurados y métricas que Sinte (carga DSP, xruns, eventos descartados, nivel),
  y los mismos indicadores en la cabecera del panel.

### Entidades clave

- **Instrumento**: uno de los 8 sonidos; tiene sus controles de sonido y una voz.
- **Pista**: un instrumento con su LEVEL, PAN, MUTE y SOLO, y su fila en el patrón.
- **Paso**: celda de la rejilla con estado apagado / normal / acento.
- **Patrón**: 16 pasos × 8 pistas.
- **Banco**: 16 patrones; uno activo y, en su caso, uno en espera para el siguiente compás.
- **Kit (preset)**: instrumentos + mezcla + ajustes del secuenciador + banco, con nombre.
- **Golpe**: disparo de un instrumento con una velocidad, venga del secuenciador, de MIDI o del teclado.
- **Transporte**: tempo, play/stop y posición, propios o los del anfitrión, más el interruptor SEQ.

## Criterios de éxito *(obligatorio)*

### Resultados medibles

- **SC-901**: En 10 minutos de reproducción a 120 BPM y 48 kHz, con y sin swing, el 100 % de los golpes cae en
  su frame calculado (error 0 frames).
- **SC-902**: Para cualquier combinación válida de parámetros, patrones, velocidades y acentos, la salida es
  siempre un número finito dentro del rango nominal.
- **SC-903**: Dos renders con los mismos argumentos producen archivos idénticos byte a byte.
- **SC-904**: Reproducir con las 8 pistas sonando a la vez no produce cortes ni chasquidos (0 xruns causados
  por el instrumento) y cuesta menos carga DSP que Sinte con 8 voces.
- **SC-905**: Guardar y volver a cargar un kit recupera el 100 % de valores y pasos. El 100 % de los archivos
  inválidos se rechaza sin cambiar el estado.
- **SC-906**: Dentro del DAW, a varios tempos (incluido un cambio a mitad), arrancando en distintas posiciones
  y en bucle, el 100 % de los golpes cae en el frame que marca la posición del anfitrión. Con el transporte
  parado o con SEQ en OFF, el secuenciador no dispara nada y las notas MIDI sí suenan.
- **SC-907**: El pico de un golpe crece siempre con la velocidad, y ninguna combinación de velocidad y acento
  saca la salida del rango nominal.
- **SC-908**: Una persona que conoce cajas de ritmos programa un patrón básico de kick, snare y hat y lo oye
  en menos de 1 minuto desde que abre la app, sin leer documentación.
- **SC-909**: Sinte (app y plugin) se comporta exactamente igual que antes: sus pruebas existentes siguen en
  verde sin modificarse.

## Supuestos

- Compás fijo de 4/4 y paso de semicorchea; los 16 pasos forman un compás.
- Velocidad *normal* del secuenciador = 100 sobre 127; el acento añade hasta el nivel que da ACCENT, sin
  pasar del límite de FR-907.
- Las teclas del ordenador asignadas a los instrumentos se fijan en el plan, siguiendo la convención de
  Sinte (fila central del teclado).
- El canal MIDI es omni; no hay aprendizaje MIDI ni mapas configurables.
- La caída de cada golpe no depende de Note Off; los golpes no tienen fase de sostenido.
- Los tests de temporización y de seguridad del proceso de audio se hacen con render offline y con un
  anfitrión de pruebas en proceso, como en las specs 001 y 008. La duración de 10 min de SC-901 corresponde
  a la prueba del motor, no al límite del CLI.
- Lo que sigue siendo responsabilidad del plan (`plan.md`): crates, tipos, hilos, colas, forma de llevar la
  edición de pasos al hilo de audio y la justificación de dependencias o widgets nuevos.

## Fuera de alcance

Samples o WAV de usuario; más de 16 pasos, otras métricas de compás o longitud variable; probabilidad,
ratchets y parámetros por paso (p-locks); deshacer/rehacer en la rejilla; encadenar patrones (modo canción); salidas individuales por pista en el plugin; efectos propios
(delay/reverb llegarán, si se piden, como envío en una spec posterior); MIDI clock externo en la app
suelta; aprendizaje MIDI; exportar el patrón como MIDI; AU y LV2.
