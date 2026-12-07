# Feature Specification: Estudio para tocar en vivo y grabar «Sinte Studio» (010)

**Feature**: `010-sinte-studio` · **Creada**: 2026-11-15 · **Estado**: borrador

**Entrada**: «¿Puedes crear un DAW para tocar en vivo y grabar música? Que se pueda agregar Sinte y
Sinte Drums para grabar o tocar.» Decisiones del usuario (2026-11-15):

- **D1** Grabar = grabar las **notas** que se tocan (MIDI, teclado, pads) en clips editables y
  **exportar** la canción a WAV. No se graba audio de entrada.
- **D2** Los instrumentos son los **motores internos** de Sinte y Sinte Drums, no plugins hospedados.
- **D3** Alcance de la primera versión: **pistas + mezclador** y **línea de tiempo / arreglo**.
  Sin grabación en bucle ni editor de notas (piano roll).
- **D4** Flujo completo hasta implementar en la misma sesión.

## Contexto

Sinte y Sinte Drums ya suenan solos y dentro de un DAW de terceros. Falta un lugar propio donde juntar
varios instrumentos, tocarlos en vivo sobre lo ya grabado y dejar una canción terminada. Sinte Studio es
un tercer producto del mismo workspace: un estudio pequeño, con pocas cosas bien hechas, el mismo sistema
de diseño y las mismas garantías de tiempo real y determinismo.

Esta spec no enmienda la constitución (v1.2.0). Sinte y Sinte Drums, app y plugin, no cambian de
comportamiento.

## Clarifications

### Session 2026-11-15

- Q: ¿Qué se graba? → A: Las notas (D1); la canción se exporta a WAV.
- Q: ¿Cómo entran los instrumentos? → A: Motores internos (D2).
- Q: ¿Qué funciones entran en la v1? → A: Pistas + mezclador y línea de tiempo (D3).
- Q: Una pista de Sinte Drums, ¿suena con su secuenciador o con lo grabado? → A: Con las dos cosas: las
  notas grabadas suenan siempre y su secuenciador de pasos sigue al transporte del estudio cuando su SEQ
  está en ON. Empieza en ON (2026-11-16: con OFF, un kit cargado no sonaba y parecía un fallo).
- Q: ¿Hay deshacer? → A: Sí, en la línea de tiempo (grabar, mover, duplicar y borrar clips). Los cambios
  de sonido y de mezcla y el borrado de pistas no entran en el historial; borrar una pista pide confirmación.

## Escenarios de usuario y pruebas *(obligatorio)*

### Historia 1 - Montar el estudio y tocar en vivo (Prioridad: P1)

Como músico, quiero añadir pistas de Sinte y de Sinte Drums, elegir una y tocarla en vivo con el teclado
del ordenador o un controlador MIDI.

**Por qué esta prioridad**: sin pistas que suenen no hay estudio.

**Prueba independiente**: se abre la app, se añade una pista SINTE y una DRUMS, se selecciona cada una y
se toca; suena la seleccionada y solo ella.

**Escenarios de aceptación**:

1. **Dado** un proyecto vacío, **cuando** pulso «+ SINTE» y «+ DRUMS», **entonces** aparecen dos pistas con
   su nombre, su tipo y su tira de mezcla, y la última añadida queda seleccionada.
2. **Dada** la pista SINTE seleccionada, **cuando** toco notas en el teclado del ordenador o por MIDI,
   **entonces** suenan con el sonido de esa pista; **cuando** selecciono la pista DRUMS, **entonces** las
   mismas entradas disparan la caja (mapa General MIDI y teclas de Sinte Drums).
3. **Dada** una nota mantenida, **cuando** cambio de pista seleccionada, **entonces** la nota de la pista
   anterior se suelta (no queda colgada).
4. **Dado** que ya hay 8 pistas, **cuando** intento añadir otra, **entonces** no se añade y los botones
   «+» aparecen desactivados.

---

### Historia 2 - Grabar lo que toco en la línea de tiempo (Prioridad: P1)

Como músico, quiero pulsar REC, tocar y que lo tocado quede como un clip en la pista seleccionada, que
suene igual al reproducirlo.

**Por qué esta prioridad**: es la mitad de la petición («grabar»).

**Prueba independiente**: se graban unas notas, se para, se vuelve al inicio y se reproduce: suenan las
mismas notas, en el mismo sitio, con la misma fuerza.

**Escenarios de aceptación**:

1. **Dado** el transporte parado, **cuando** pulso REC, **entonces** el transporte arranca grabando en la
   pista seleccionada desde la posición del cursor; **cuando** pulso STOP, **entonces** aparece un clip que
   empieza en el compás donde empezó la toma y acaba en el compás donde terminó, con las notas tocadas.
2. **Dada** una toma grabada, **cuando** la reproduzco, **entonces** cada nota empieza en el frame exacto
   que corresponde a su posición musical y al tempo, con la velocidad grabada y la misma duración.
3. **Dada** una nota todavía pulsada al pulsar STOP, **entonces** la nota se cierra en el instante del STOP.
4. **Dada** una toma sin ninguna nota, **entonces** no se crea ningún clip.
5. **Dado** un clip ya grabado en la pista, **cuando** grabo otra vez sobre el mismo tramo, **entonces** lo
   anterior sigue sonando mientras grabo y se crea un clip nuevo encima (sobregrabación); suenan los dos.
6. **Dado** el METRO activado, **cuando** el transporte corre, **entonces** suena un clic en cada negra, más
   agudo en la primera del compás; el clic nunca aparece en la exportación.
7. **Dado** que cambio el TEMPO tras grabar, **entonces** las notas siguen en el mismo compás y tiempo
   (la posición es musical, no en segundos).

---

### Historia 3 - Mezclar (Prioridad: P1)

Como músico, quiero ajustar volumen y panorama de cada pista, silenciarla o escucharla sola, y ver sus
niveles.

**Por qué esta prioridad**: sin mezcla, varias pistas no se pueden equilibrar.

**Prueba independiente**: con dos pistas sonando, MUTE en una la calla, SOLO en otra deja solo esa, y el
volumen y el panorama se oyen sin clics.

**Escenarios de aceptación**:

1. **Dada** una pista sonando, **cuando** muevo su VOLUME o su PAN, **entonces** el cambio se oye suave,
   sin chasquidos ni escalones.
2. **Dadas** varias pistas, **cuando** activo SOLO en una o varias, **entonces** solo suenan las que tienen
   SOLO; **cuando** activo MUTE, **entonces** esa pista no suena aunque tenga SOLO.
3. **Dado** cualquier ajuste de la mezcla, **entonces** la salida nunca sale del rango nominal (limitador
   suave en el MASTER).
4. Cada tira muestra el nivel de su pista y la tira MASTER el de la salida.

---

### Historia 4 - Arreglar la canción en la línea de tiempo (Prioridad: P2)

Como músico, quiero mover, duplicar y borrar clips, colocar el cursor donde quiera y deshacer errores.

**Por qué esta prioridad**: convierte tomas sueltas en una canción; se puede grabar sin ello.

**Prueba independiente**: se duplica un clip de batería cuatro veces, se mueve un clip de bajo un compás
y se deshace el último cambio; la reproducción refleja cada paso.

**Escenarios de aceptación**:

1. **Dado** un clip, **cuando** lo arrastro en horizontal, **entonces** se mueve ajustándose a la negra
   más cercana y nunca antes del compás 1.
2. **Dado** un clip seleccionado, **cuando** pulso DUP (o `Ctrl`+`D`), **entonces** aparece una copia justo
   detrás y queda seleccionada; **cuando** pulso DEL (o `Supr`), **entonces** el clip desaparece.
3. **Dado** cualquier cambio de la línea de tiempo, **cuando** pulso UNDO (`Ctrl`+`Z`), **entonces** vuelve
   el estado anterior; REDO (`Ctrl`+`Shift`+`Z`) lo rehace. El historial guarda al menos 64 pasos.
4. **Dado** el transporte en marcha, **cuando** muevo o borro un clip, **entonces** la reproducción sigue sin
   cortarse y sin notas colgadas.
5. **Cuando** hago clic en la regla de compases, **entonces** el cursor salta a ese compás; «⏮» lo lleva al
   compás 1. La vista enseña 16 compases y se desplaza con ◀ ▶ o la rueda.

---

### Historia 5 - Dar sonido a cada pista (Prioridad: P2)

Como músico, quiero abrir el panel completo de Sinte o de Sinte Drums de una pista, cargar sus presets y
ajustar el sonido, y en las pistas de batería usar también su secuenciador de pasos.

**Por qué esta prioridad**: los sonidos por defecto bastan para grabar, pero una canción necesita los suyos.

**Prueba independiente**: se abre EDIT en una pista SINTE, se carga un preset de fábrica y se vuelve; la
pista suena con ese preset. En una pista DRUMS con SEQ en ON, el patrón suena alineado con el compás.

**Escenarios de aceptación**:

1. **Dada** una pista, **cuando** pulso EDIT, **entonces** se muestra el panel de su instrumento (el mismo que
   la app suelta, con presets, perillas y teclado), y ARRANGE vuelve a la vista del estudio.
2. **Dada** una pista DRUMS con SEQ en ON, **cuando** arranco el transporte en el compás N, **entonces** su
   patrón empieza alineado con el compás N y sigue el TEMPO del estudio; con el transporte parado, el
   secuenciador no dispara nada.
3. Cada pista guarda su propio sonido: cambiar una no cambia otra del mismo tipo.

---

### Historia 6 - Guardar y abrir proyectos (Prioridad: P1)

Como músico, quiero guardar el proyecto con un nombre y volver a abrirlo tal cual.

**Por qué esta prioridad**: sin guardar, lo grabado se pierde al cerrar.

**Prueba independiente**: se guarda un proyecto con pistas, sonidos, mezcla y clips, se cierra la app, se
abre y se exporta: el WAV es idéntico al exportado antes de cerrar.

**Escenarios de aceptación**:

1. **Dado** un proyecto, **cuando** pulso SAVE y escribo un nombre válido, **entonces** se guarda en el
   directorio de proyectos; si ya tenía nombre, SAVE lo sobrescribe sin preguntar.
2. **Cuando** elijo un proyecto con ◀ ▶ y pulso OPEN, **entonces** se recuperan el 100 % de pistas, sonidos,
   mezcla, tempo y clips. NEW deja un proyecto vacío.
3. **Dado** un archivo dañado, demasiado grande o de otro formato, **cuando** lo abro, **entonces** se rechaza
   con un mensaje claro y el proyecto actual no cambia.
4. Un `*` junto al nombre indica cambios sin guardar.

---

### Historia 7 - Exportar la canción a WAV (Prioridad: P1)

Como músico, quiero exportar la canción a un WAV para escucharla fuera del estudio, desde el panel o desde
la línea de comandos.

**Por qué esta prioridad**: es el resultado final de la grabación (D1).

**Prueba independiente**: `sinte-studio render proyecto.json cancion.wav` produce un WAV; dos ejecuciones
dan archivos idénticos byte a byte.

**Escenarios de aceptación**:

1. **Dado** un proyecto con clips, **cuando** exporto, **entonces** el WAV va desde el compás 1 hasta el final
   del último clip más una cola (2 s por defecto), con la mezcla del proyecto y sin metrónomo.
2. Dos exportaciones del mismo proyecto producen archivos idénticos byte a byte.
3. **Dado** un proyecto sin clips, **cuando** exporto, **entonces** se informa de que no hay nada que exportar.
4. Desde el panel, EXPORT escribe `<nombre>.wav` junto al proyecto sin bloquear el audio en vivo.

### Casos límite

- Cola de eventos llena: el evento se descarta y se cuenta en las métricas; nunca se bloquea el audio.
- Más notas que el límite por proyecto: la grabación deja de añadir notas y la cabecera avisa.
- Mover un clip más allá del final de la vista desplaza la vista; nunca más allá del límite de compases.
- Borrar la pista seleccionada: pide confirmación, se borran sus clips y se selecciona otra si queda alguna.
- Sin dispositivo de audio o sin MIDI: la app se abre igual en modo «Sin audio» / «Sin MIDI» y puede
  guardar, abrir y exportar.
- Tempo, volumen o panorama fuera de rango en un archivo: se saturan al rango; valores no finitos: archivo
  rechazado.
- Borrar o mover clips mientras suenan: las notas de los clips afectados se sueltan (sin colgadas).

## Requisitos *(obligatorio)*

### Requisitos funcionales

**Producto y pistas**

- **FR-1001**: Sinte Studio es una aplicación aparte (`sinte-studio`) del mismo workspace. Sinte y Sinte
  Drums no cambian de comportamiento.
- **FR-1002**: Un proyecto tiene de 0 a 8 pistas. Cada pista es de tipo SINTE (motor de Sinte) o DRUMS (motor
  de Sinte Drums), tiene un nombre automático según su posición («SINTE 1», «DRUMS 2»…), su propio sonido y
  su tira de mezcla.
- **FR-1003**: Se pueden añadir pistas de cada tipo y borrar la seleccionada. Borrar una pista borra sus clips;
  como no se puede deshacer, pide confirmación (segundo clic en el mismo botón).
- **FR-1004**: Siempre hay como mucho una pista seleccionada: recibe la entrada en vivo y es la que graba.

**Tocar en vivo**

- **FR-1010**: La entrada en vivo (teclado del ordenador, teclado en pantalla de los paneles y MIDI omni) va a
  la pista seleccionada. En pistas SINTE el teclado sigue el mapa de Sinte; en DRUMS, el de Sinte Drums.
- **FR-1011**: Al cambiar de pista seleccionada, de proyecto o al parar, ninguna nota queda colgada.
- **FR-1012**: Lo que se toca en vivo se oye con la latencia del dispositivo, igual que en las apps sueltas.

**Transporte y grabación**

- **FR-1020**: Transporte con ⏮ (al compás 1), PLAY/STOP (también `espacio`), REC, METRO y TEMPO (40–300 BPM,
  120 por defecto). Compás fijo 4/4. Se muestra la posición como compás y tiempo.
- **FR-1021**: Las posiciones de notas y clips son musicales (resolución de 960 divisiones por negra); el
  tiempo real se deriva del TEMPO.
- **FR-1022**: REC arranca el transporte si está parado y graba en la pista seleccionada las notas en vivo con
  su posición (la del momento en que se oyeron), velocidad y duración. Sin pista seleccionada, REC no hace nada.
- **FR-1023**: Al parar, la toma se convierte en un clip: empieza en el inicio del compás donde empezó la toma
  y acaba en el final del compás donde acabó. Las notas sin soltar se cierran al parar. Una toma vacía no
  crea clip. La grabación es una acción deshacible.
- **FR-1024**: Durante la grabación siguen sonando los clips existentes de todas las pistas (sobregrabación).
- **FR-1025**: Al reproducir, cada nota empieza y termina en el frame exacto que le corresponde (sin error
  acumulado) y las notas de un clip se cortan en su final.
- **FR-1026**: METRO añade un clic por negra (acentuado en la primera del compás) solo en la salida en vivo.
- **FR-1027**: Con el transporte en marcha, mover el cursor, editar clips o cambiar el tempo no corta la
  reproducción y no deja notas colgadas.

**Pistas DRUMS y sonido**

- **FR-1030**: Cada pista tiene un botón EDIT que muestra el panel completo de su instrumento (presets,
  perillas, teclado o rejilla), con el mismo comportamiento que la app suelta, y ARRANGE vuelve al estudio.
- **FR-1031**: En una pista DRUMS, el secuenciador de pasos sigue al transporte del estudio (tempo, posición,
  play/stop) cuando su SEQ está en ON; una pista DRUMS nueva empieza en ON (los proyectos guardados
  conservan su valor). Las notas grabadas suenan siempre.

**Mezcla**

- **FR-1040**: Cada pista tiene VOLUME (de silencio a +6 dB, 0 dB por defecto), PAN (−1 a +1), MUTE y SOLO. Hay un
  MASTER con VOLUME y limitador suave. Si alguna pista tiene SOLO, solo suenan las pistas con SOLO; MUTE gana.
- **FR-1041**: Los cambios de VOLUME y PAN se suavizan (sin clics). Medidor de nivel por pista y en MASTER.

**Línea de tiempo**

- **FR-1050**: Una fila por pista con sus clips sobre una regla de compases; cada clip dibuja sus notas en
  miniatura. La vista enseña 16 compases y se desplaza con ◀ ▶ o la rueda. Un cursor marca la posición.
- **FR-1051**: Un clip se selecciona con un clic y se mueve arrastrando, ajustado a la negra, en su pista y
  nunca antes del compás 1 ni después del último compás permitido.
- **FR-1052**: DUP (`Ctrl`+`D`) duplica el clip seleccionado justo detrás; DEL (`Supr`) lo borra.
- **FR-1053**: UNDO/REDO (`Ctrl`+`Z` / `Ctrl`+`Shift`+`Z`) con al menos 64 pasos de historial para grabar,
  mover, duplicar y borrar clips. Borrar una pista no entra en el historial (FR-1003).
- **FR-1054**: Hacer clic en la regla mueve el cursor a ese compás.

**Proyectos y exportación**

- **FR-1060**: Un proyecto se guarda como JSON legible identificado como proyecto de Sinte Studio, con: tempo,
  METRO, MASTER, pistas (tipo, mezcla y sonido completo, incluidos patrones y SEQ de las DRUMS) y
  clips con sus notas. Límite de 4 MiB. Al leer se valida todo; un archivo inválido se rechaza sin cambiar
  nada. Los valores fuera de rango se saturan.
- **FR-1061**: Los proyectos viven en una subcarpeta `projects/` del directorio de datos de Sinte. Barra de
  proyecto con ◀ ▶ para elegir, OPEN, NEW, SAVE (con nombre validado como los presets) y `*` con cambios.
- **FR-1062**: Exportar produce un WAV estéreo de 32 bits en coma flotante desde el compás 1 hasta el final del
  último clip más la cola, determinista (mismos bytes con el mismo proyecto), sin metrónomo. Desde el panel se
  hace en segundo plano, sin cortar el audio en vivo.
- **FR-1063**: `sinte-studio render <proyecto.json> <salida.wav> [--tail <s>] [--sample-rate] [--force]` exporta
  sin audio ni pantalla. Frecuencias: 44,1 / 48 / 88,2 / 96 kHz. Duración máxima: 30 min de canción más 30 s
  de cola.
- **FR-1064**: `sinte-studio play [--project <ruta>]` abre el estudio (con un proyecto, si se indica);
  `sinte-studio devices` lista audio y MIDI. Mismas opciones globales de logs y códigos de salida que `sinte`.

**Límites y observabilidad**

- **FR-1070**: Límites fijos: 8 pistas, 512 compases, 256 clips, 65 536 notas por proyecto, 4 MiB por archivo.
- **FR-1071**: Mismos logs estructurados y métricas (carga DSP, xruns, eventos descartados, nivel) e
  indicadores en la cabecera que Sinte. El audio no registra logs.
- **FR-1072**: Mismo tema, rejilla e interacción (Principio IX): cada control muestra su valor con unidad,
  ninguno se solapa y su zona interactiva mide al menos 24 × 24 unidades de diseño.

### Entidades clave

- **Proyecto**: nombre, tempo, METRO, MASTER, pistas y clips.
- **Pista**: tipo (SINTE/DRUMS), posición (que da su nombre), sonido, mezcla (VOLUME, PAN, MUTE, SOLO).
- **Clip**: pista, inicio y duración (en divisiones de negra), lista de notas.
- **Nota grabada**: posición relativa al clip, duración, número MIDI y velocidad.
- **Toma**: notas en vivo grabadas desde REC hasta STOP; al parar se convierte en clip.
- **Transporte**: tempo, en marcha / parado, grabando, posición.
- **Historial**: estados anteriores y posteriores de la línea de tiempo para UNDO/REDO.

## Criterios de éxito *(obligatorio)*

### Resultados medibles

- **SC-1001**: Al reproducir, el 100 % de las notas de los clips empieza y termina en su frame calculado
  (error 0 frames) durante 10 minutos de canción, a varios tempos.
- **SC-1002**: Una toma grabada y reproducida conserva el 100 % de sus notas con su velocidad, y su posición con
  un error no mayor que un bloque de audio del dispositivo.
- **SC-1003**: Dos exportaciones del mismo proyecto son idénticas byte a byte, y guardar + abrir + exportar
  da el mismo archivo que exportar sin guardar.
- **SC-1004**: Para cualquier combinación válida de mezcla, sonidos y notas, la salida es finita y está en el
  rango nominal.
- **SC-1005**: Con 8 pistas sonando a la vez el estudio no produce cortes (0 xruns causados por el motor) en
  un bloque de 512 frames a 48 kHz.
- **SC-1006**: El 100 % de los archivos de proyecto inválidos se rechaza sin cambiar el proyecto abierto.
- **SC-1007**: Una persona que sabe tocar graba una línea de batería y una de bajo y las exporta en menos de
  5 minutos desde que abre la app, sin leer documentación.
- **SC-1008**: Sinte y Sinte Drums (apps y plugin) se comportan igual: sus pruebas siguen en verde sin
  modificarse.

## Supuestos

- Compás 4/4 fijo y tempo único por proyecto (sin automatización de tempo).
- La posición grabada de una nota en vivo es la del bloque de audio en que sonó; la precisión es la del
  búfer del dispositivo (lo que se oyó es lo que se graba).
- Sin cuenta atrás antes de grabar ni cuantización (fuera de alcance por D3).
- Velocidad del teclado del ordenador = la de cada app suelta.
- El directorio de datos es el mismo que el de presets; los proyectos van en `projects/`.
- Lo que es responsabilidad del plan: crates, tipos, hilos, colas, cómo llega el arreglo al hilo de audio
  y la justificación de dependencias o widgets nuevos.

## Fuera de alcance

Grabación de audio de entrada (micrófono, línea) y pistas de audio; hospedar plugins CLAP/VST3; grabación en
bucle y cuantización; editor de notas (piano roll); automatización; cambios de tempo o de compás dentro de la
canción; efectos de envío o buses; exportar por pistas (stems) o a MIDI; importar MIDI; renombrar pistas;
recortar clips; varias pistas grabando a la vez; MIDI por canal; Sinte Studio como plugin.
