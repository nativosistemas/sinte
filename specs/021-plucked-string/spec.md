# Feature Specification: Cuerda pulsada (Karplus-Strong)

**Feature**: `021-plucked-string` · **Estado**: implementado · **Fecha**: 2026-12-16

## Contexto

Sinte Osc genera sus notas con un oscilador de formas fijas (senoidal, triangular, cuadrada, pulso, sierra,
ruido, sierra+pulso). Con un filtro y una envolvente se acerca a un pluck, pero no a una cuerda de verdad: en
una guitarra cada armónico se apaga a su ritmo (los agudos antes que la fundamental) y cada nota suena un poco
distinta. La síntesis de cuerda pulsada de Karplus-Strong reproduce eso con una línea de retardo realimentada:
una ráfaga de ruido corta (la púa) circula por la línea, y un filtro en el lazo la va apagando.

## Historias de usuario

- **US1 (P1)**: Como músico quiero elegir la forma PLUCK en el oscilador para que cada nota suene como una
  cuerda pulsada, afinada a la nota que toco.
  *Aceptación*: con PLUCK y la nota A4, el periodo de la señal corresponde a 440 Hz (±5 cents); con A3, a 220 Hz.
- **US2 (P1)**: Quiero un control TONE para pasar de una cuerda apagada y oscura (nailon) a una brillante y
  larga (acero).
  *Aceptación*: con TONE alto la nota tiene más energía en los agudos y dura más que con TONE bajo.
- **US3 (P1)**: Quiero que los armónicos agudos se apaguen antes que la fundamental, como en una guitarra.
  *Aceptación*: medio segundo después del ataque, la parte aguda del espectro cayó más que la fundamental.
- **US4 (P2)**: Quiero usar la cuerda con todo lo demás del Osc: filtro, envolventes, LFO (vibrato), DETUNE
  estéreo, SUB, polifonía, efectos, presets, plugin, web y el servidor MCP.
- **US5 (P2)**: Con los valores por defecto nada cambia: los presets y proyectos guardados suenan igual.

## Requisitos funcionales

- **FR-2101**: Forma de onda PLUCK, índice 7, al final de `Waveform::ALL` (presets y automatización estables).
  Etiqueta «Pluck»; CLI `--waveform pluck`.
- **FR-2102**: Cada voz lleva una cuerda por canal (L y R, para que DETUNE y el vibrato funcionen igual que con
  el oscilador). Algoritmo por canal y por muestra:
  `x = línea[escritura − N]` → paso todo de primer orden (afinación fraccionaria) → promedio de dos puntos
  `(1 − c) · y[n] + c · y[n−1]` → ganancia `g` → se escribe en la línea (más la púa mientras dura) y es la salida.
  La longitud total del lazo en la fundamental (`N` + retardo del paso todo + retardo de fase del promedio)
  es `fs / f`.
- **FR-2103**: La púa: al empezar una nota se suma a la entrada de la línea, durante un periodo, ruido
  diferenciado (sin continua) que pasa por un paso bajo de un polo. Si la voz arranca desde silencio la línea se
  vacía antes; si la nota se redispara sobre una cuerda que suena (legato, robo de voz), la púa se suma a lo que
  ya vibra. Ambos canales reciben la misma púa.
- **FR-2104**: TONE 0–100 % (50 %), un solo control para el carácter de la cuerda:
  - promedio del lazo `c` de `PLUCK_DAMPING_DARK` (0 %) a `PLUCK_DAMPING_BRIGHT` (100 %): menos pérdida de agudos;
  - caída de la fundamental (T60, que fija `g = 10^(−3 / (T60 · f))`) de `PLUCK_DECAY_DARK_S` a
    `PLUCK_DECAY_BRIGHT_S`;
  - paso bajo de la púa de `PLUCK_PICK_DARK` a `PLUCK_PICK_BRIGHT` (púa más o menos brillante).
  TONE se suaviza como el resto de parámetros. Con otras formas de onda no hace nada (como PW fuera de PULSE).
- **FR-2105**: La frecuencia de la cuerda sale de la misma afinación que el oscilador (nota, COARSE, FINE,
  DETUNE, vibrato del LFO), saturada a `[PLUCK_MIN_HZ, MAX_FREQUENCY_RATIO · fs]`. Por debajo de
  `PLUCK_MIN_HZ` (20 Hz) la cuerda se queda en 20 Hz.
- **FR-2106**: Con PLUCK la cuerda reemplaza a la forma de onda; el resto de la voz no cambia: SUB se suma igual,
  después van el filtro, la envolvente de amplitud (al soltar la tecla el release apaga la cuerda, como apoyar
  la mano), INVERT, volumen, PAN y efectos. PHASE, ST PHASE y RAND no afectan a la cuerda.
- **FR-2107**: Las líneas de retardo se reservan en `Voice::new` con el largo de `fs / PLUCK_MIN_HZ`
  (nunca en el callback). Vaciar la línea al pulsar es trabajo acotado sin reservas.
- **FR-2108**: Lo que circula por la línea se acota a `±PLUCK_LIMIT` y la salida sigue finita y acotada con
  cualquier combinación de parámetros (contrato del motor).
- **FR-2109**: 1 `ParamId` nuevo al FINAL de la lista: `pluck_tone` (nombre «PLUCK TONE»). Presets y proyectos
  antiguos cargan con el valor por defecto.
- **FR-2110**: GUI: el selector WAVE gana PLUCK (con su icono) y la fila del OSCILLATOR gana la perilla TONE. Para
  que quepan las nueve perillas sin solaparse, la columna de fuentes (OSCILLATOR y LFO) se ensancha y las del
  filtro y la salida se estrechan un poco.
- **FR-2111**: CLI `render`: `--waveform pluck` y `--pluck-tone`. Plugin CLAP/VST3: «Pluck Tone» en el módulo
  Oscillator. Web y MCP lo heredan (las claves y opciones salen de la tabla de parámetros); la descripción de
  `osc_save_preset` lista el preset nuevo.
- **FR-2112**: Preset de fábrica «Acoustic Guitar»: PLUCK, POLY, TONE alto, filtro abierto, release medio y
  algo de reverb.

## Fuera de alcance

Posición de la púa (filtro peine sobre la ráfaga), cuerpo de la guitarra (resonancias de la caja), acoplamiento
entre cuerdas, pitch bend continuo sin vibrato, una perilla de caída separada de TONE (la caída fina se hace con
la envolvente de amplitud).

## Criterios de éxito

- **SC-2101**: Tests: afinación de A3 y A4 dentro de ±5 cents a 44,1 y 48 kHz; los agudos caen antes que la
  fundamental; TONE alto suena más brillante y largo que TONE bajo; la púa no deja continua; redisparo sin
  vaciar; DETUNE separa L y R; con otra forma de onda TONE no cambia nada.
- **SC-2102**: Propiedad: salida finita y acotada con cualquier combinación de parámetros, incluida PLUCK.
- **SC-2103**: Los valores por defecto suenan igual que antes (las formas existentes no cambian).
