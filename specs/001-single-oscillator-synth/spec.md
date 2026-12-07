# Feature Specification: Sintetizador de un oscilador (Sinte Osc)

**Feature Branch**: `001-single-oscillator-synth`

**Created**: 2026-11-05

**Status**: Approved

**Input**: User description: "Software sintetizador escrito en Rust, con interfaz gráfica inspirada en un
panel de osciladores clásico (selector de forma de onda con iconos, deslizadores verticales PHASE OFS /
DETUNE, perillas COARSE / FINE / fase estéreo / volumen, perilla PHASE RAND en la barra inferior,
estética azul metálica). Un solo oscilador por ahora."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Tocar notas con un oscilador (Priority: P1) 🎯 MVP

Un músico abre la aplicación, elige una forma de onda (seno, triángulo, cuadrada, pulso, sierra o
ruido) en el panel y toca notas con el teclado del ordenador o con un controlador MIDI conectado.
Oye el tono correspondiente sin clics al pulsar y soltar las teclas.

**Why this priority**: Sin producir sonido afinado no existe sintetizador; es el mínimo producto viable.

**Independent Test**: Abrir la app, pulsar la tecla `A` (nota C4) y oír un tono a ~261,6 Hz; cambiar la
forma de onda y oír el cambio de timbre inmediatamente.

**Acceptance Scenarios**:

1. **Given** la app abierta con forma de onda Seno, **When** el usuario mantiene pulsada la tecla `A`,
   **Then** suena un C4 (261,63 Hz ± 0,5 %) hasta que la suelta, y se apaga sin clic audible.
2. **Given** una nota sonando, **When** el usuario selecciona Sierra en el panel, **Then** el timbre cambia
   en menos de 50 ms sin interrumpir la nota.
3. **Given** un controlador MIDI conectado, **When** envía Note On 69 velocidad 100, **Then** suena A4 (440 Hz).
4. **Given** dos teclas pulsadas (C4 y luego E4), **When** se suelta E4, **Then** vuelve a sonar C4
   (monofónico, prioridad a la última nota).

---

### User Story 2 - Modelar el timbre con los controles del panel (Priority: P2)

El músico ajusta la afinación gruesa (semitonos), fina (cents), desafinado estéreo, desfase de fase,
fase estéreo, aleatoriedad de fase, inversión, panorama y volumen. Todos los cambios son audibles en
tiempo real y sin "zipper noise".

**Why this priority**: Es lo que convierte un generador de tonos en un instrumento expresivo.

**Independent Test**: Con una nota sostenida, girar COARSE a +12 y comprobar que el tono sube una octava;
girar DETUNE y oír ensanchamiento estéreo; bajar VOLUME a 0 y obtener silencio.

**Acceptance Scenarios**:

1. **Given** una nota A4 sonando, **When** COARSE = +12, **Then** la frecuencia es 880 Hz ± 0,5 %.
2. **Given** una nota A4 sonando, **When** FINE = +100 cents, **Then** la frecuencia es 466,16 Hz ± 0,5 %.
3. **Given** cualquier ajuste, **When** el usuario mueve una perilla rápidamente, **Then** no hay
   discontinuidades mayores que las de la propia forma de onda (parámetros suavizados).
4. **Given** VOLUME = 0, **Then** la salida es silencio digital (|muestra| < 1e-6) tras el suavizado.
5. **Given** cualquier control, **When** el usuario hace doble clic, **Then** vuelve a su valor por defecto.

---

### User Story 3 - Render offline a WAV desde la línea de comandos (Priority: P3)

Un desarrollador o un pipeline de CI genera un archivo WAV reproducible con una nota y unos
parámetros dados, sin dispositivo de audio ni pantalla.

**Why this priority**: Permite pruebas automatizadas end-to-end, comparación de regresiones y uso headless.

**Independent Test**: `sinte render --note 69 --seconds 1 --waveform saw out.wav` crea un WAV estéreo
válido de 1 s a 48 kHz cuya frecuencia fundamental medida es 440 Hz ± 0,5 %.

**Acceptance Scenarios**:

1. **Given** argumentos válidos, **When** se ejecuta el render, **Then** se crea el WAV y el proceso sale con código 0.
2. **Given** `--seconds 1000`, **Then** el proceso rechaza el valor (máximo 60 s) con código 2 y un mensaje claro.
3. **Given** los mismos argumentos y la misma semilla, **When** se renderiza dos veces, **Then** los
   archivos son idénticos byte a byte (determinismo, incluido el ruido y PHASE RAND).

---

### User Story 4 - Monitoreo del motor de audio (Priority: P3)

El usuario ve en la barra inferior la carga DSP y el número de xruns; el operador obtiene logs
estructurados (texto o JSON) con el ciclo de vida del audio y avisos de sobrecarga.

**Why this priority**: Diagnosticar problemas de rendimiento y de dispositivo sin depurador.

**Independent Test**: Lanzar con `--log-format json`, comprobar que la salida contiene un evento
`audio_stream_started` con `sample_rate` y `channels`, y eventos periódicos `engine_metrics`.

**Acceptance Scenarios**:

1. **Given** la app en marcha, **Then** la barra inferior muestra la carga DSP (%) actualizada al menos 4 veces por segundo.
2. **Given** carga DSP > 80 % durante una ventana de monitoreo, **Then** se registra un `WARN` estructurado.
3. **Given** que no hay dispositivo de audio, **Then** la GUI se abre igualmente, muestra "Sin audio" y
   se registra un `ERROR` con la causa; la aplicación no se cierra.

---

### Edge Cases

- **Frecuencia por encima de Nyquist** (nota 127 + COARSE +24): la frecuencia se satura a 0,45 × sample rate.
- **Valores no finitos** (`NaN`, `inf`) recibidos para un parámetro: se ignoran y se conserva el valor anterior.
- **Valores fuera de rango**: se saturan al límite del rango.
- **Cola de eventos llena** (ráfaga MIDI): el evento se descarta, se incrementa el contador
  `dropped_events` y nunca se bloquea el hilo de audio.
- **Más de 16 notas pulsadas a la vez**: se ignoran las nuevas pulsaciones hasta liberar espacio en la pila de notas.
- **Note Off de una nota no pulsada**: se ignora.
- **Note On con velocidad 0**: se trata como Note Off (convención MIDI).
- **Dispositivo con 1 canal**: se envía la mezcla mono `(L+R)/2`; con más de 2 canales, los extra reciben silencio.
- **Error del stream en ejecución** (dispositivo desconectado): se registra, se muestra "Sin audio" y la GUI sigue operativa.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: El sistema MUST generar un único oscilador con las formas de onda: Seno, Triángulo,
  Cuadrada, Pulso (ciclo de trabajo 25 %), Sierra y Ruido.
- **FR-002**: El sistema MUST reducir el aliasing de las formas con discontinuidades (cuadrada, pulso, sierra).
- **FR-003**: El sistema MUST ser monofónico con prioridad a la última nota y pila de hasta 16 notas.
- **FR-004**: El sistema MUST aceptar notas desde el teclado del ordenador (dos filas, estilo piano,
  con cambio de octava) y desde cualquier puerto de entrada MIDI disponible.
- **FR-005**: El sistema MUST aplicar una envolvente anti-clic fija (ataque 5 ms, release 30 ms) a cada nota.
- **FR-006**: El sistema MUST ofrecer los controles COARSE, FINE, DETUNE (estéreo), PHASE OFS,
  STEREO PHASE, PHASE RAND, INVERT, PAN y VOLUME con los rangos de `data-model.md`.
- **FR-007**: Los parámetros continuos MUST suavizarse para evitar zipper noise (constante de tiempo 10 ms).
- **FR-008**: La salida MUST ser estéreo, acotada a `[-1, 1]` y finita en todo momento.
- **FR-009**: El sistema MUST ofrecer un modo de render offline a WAV (estéreo, 32-bit float) determinista.
- **FR-010**: El render offline MUST validar sus entradas: nota 0–127, duración (0, 60] s,
  sample rate ∈ {44100, 48000, 88200, 96000}, ruta de salida con extensión `.wav`.
- **FR-011**: El sistema MUST publicar métricas del motor (callbacks, frames, xruns, eventos descartados,
  carga DSP actual y máxima) y registrarlas periódicamente.
- **FR-012**: El sistema MUST producir logs estructurados en formato `pretty` o `json`, nivel configurable.
- **FR-013**: El sistema MUST seguir funcionando (GUI operativa) si no hay dispositivo de audio o MIDI.
- **FR-014**: La GUI MUST reproducir el estilo del panel de referencia adaptado a un oscilador:
  insignia numérica del oscilador, rejilla de iconos de forma de onda, deslizadores verticales PHASE OFS
  y DETUNE, perillas COARSE (valor numérico al centro), FINE, STEREO PHASE, PAN y VOLUME,
  y barra inferior con PHASE RAND, título del producto y estado del motor.
- **FR-015**: Cada control MUST mostrar su valor con unidad al pasar el ratón o arrastrar, admitir
  arrastre vertical (Shift = ajuste fino), rueda del ratón y doble clic para restablecer.

### Key Entities

- **OscillatorParams**: conjunto de parámetros de usuario del oscilador (forma de onda, afinación, fase, mezcla).
- **NoteEvent**: evento de nota (on/off, número de nota, velocidad) producido por teclado o MIDI.
- **NoteStack**: pila monofónica de notas pulsadas.
- **EngineMetrics**: contadores y medidas de salud del motor de audio.
- **RenderRequest**: petición validada de render offline.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: La afinación medida de cualquier nota 21–108 con Seno está dentro de ± 0,5 % de la teórica (A4 = 440 Hz).
- **SC-002**: Renderizar un bloque de 512 frames estéreo a 48 kHz cuesta < 50 µs en un PC de escritorio
  (< 0,5 % del presupuesto de 10,7 ms del bloque), medido con el benchmark del motor.
- **SC-003**: Latencia del teclado a sonido dominada solo por el búfer del dispositivo (sin búferes extra en el motor).
- **SC-004**: 0 reservas de memoria en el callback de audio (verificado por diseño y revisión; tests de motor sin alloc).
- **SC-005**: Cobertura de líneas de `sinte-core` ≥ 85 %; todos los gates de CI en verde.
- **SC-006**: Dos renders con los mismos argumentos producen archivos idénticos byte a byte.

## Assumptions

- Un solo oscilador y una sola voz (monofónico); la polifonía y los osciladores 2 y 3 quedan para especificaciones futuras.
- No hay sistema de presets ni persistencia de parámetros en esta versión.
- La velocidad MIDI no modula el volumen en esta versión (solo se usa para distinguir Note Off con velocidad 0).
- El nombre y la marca son propios ("Sinte Osc"); la GUI se inspira en la disposición y estética
  del panel de referencia sin copiar logotipos ni marcas de terceros.
- La afinación de referencia es A4 = 440 Hz, temperamento igual.
