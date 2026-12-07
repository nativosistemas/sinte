# Feature Specification: Sub-oscilador, PWM y chorus (estilo Juno)

**Feature**: `012-juno-sub-pwm-chorus` · **Estado**: implementado · **Fecha**: 2026-11-23

## Contexto

Sinte tiene la arquitectura de un Juno-106 (un oscilador por voz, filtro, ADSR, LFO, polifonía), pero le faltan
tres rasgos que definen su sonido: el sub-oscilador una octava abajo, la modulación del ancho de pulso (PWM) y el
chorus estéreo de dos modos.

## Historias de usuario

- **US1 (P1)**: Como músico quiero un SUB (cuadrada una octava abajo) mezclable para engordar bajos y pads.
  *Aceptación*: con SUB al 100 % y una nota A3, el espectro tiene energía en 110 Hz.
- **US2 (P1)**: Quiero ajustar el ancho del pulso (PW) y modularlo con el LFO (PWM) para el típico sonido de cuerdas.
  *Aceptación*: con la onda PULSE y LFO PWM > 0, el ciclo de trabajo varía al ritmo del LFO, sin clics.
- **US3 (P1)**: Quiero un chorus con modos I, II e I+II que ensanche el sonido en estéreo.
  *Aceptación*: con el chorus encendido, una nota mono produce L ≠ R.
- **US5 (P1)**: Quiero sierra y pulso sonando a la vez, como los interruptores del Juno, para pads y cuerdas más ricos.
  *Aceptación*: la forma SAW+PULSE es la suma de ambas; su parte de pulso sigue a PW y PWM.
- **US4 (P2)**: Con los valores por defecto el sonido no cambia (presets y proyectos antiguos suenan igual).

## Requisitos funcionales

- **FR-1201**: SUB 0–100 % (0): cuadrada band-limited (`PolyBLEP`) a la mitad de la frecuencia de cada canal,
  sumada antes del filtro: `osc + SUB · sub`, normalizada por `1 / (1 + SUB_MIX_NORMALIZE · SUB)`. Su fase se reinicia
  con la del oscilador; ignora PHASE OFS / ST PHASE.
- **FR-1202**: PW 5–50 % (25 %, el pulso de siempre): ciclo de trabajo de la onda PULSE. La cuadrada sigue al 50 %.
- **FR-1203**: LFO PWM 0–100 % (0): `duty = PW + LFO · PWM · MAX_PWM_SWING`, acotado a `[MIN_PULSE_DUTY, 1 − MIN_PULSE_DUTY]`.
  Solo afecta a la onda PULSE. PW, SUB y PWM se suavizan como el resto de parámetros.
- **FR-1204**: CHORUS: OFF / I / II / I+II (OFF). Dos líneas cortas (una por canal) moduladas por un triángulo en
  contrafase (L +, R −), como el chorus BBD del Juno: I = 0,5 Hz, II = 0,83 Hz (más profundo), I+II = 8 Hz y poca
  profundidad (vibrato rápido). Retardo entre ~1,5 y ~5,5 ms; paso bajo de un polo en el húmedo (BBD).
  `salida = seco · (1 − m) + (seco + húmedo) · m · CHORUS_WET_GAIN`, con `m` suavizado (fundido entre modos).
- **FR-1205**: Cadena: `Σ voces · volumen · pan → CHORUS → DELAY → REVERB → limitador`. Con OFF y `m` asentado en 0
  el chorus no procesa (bypass bit a bit, FR-505).
- **FR-1206**: Búfer del chorus reservado en `Engine::new` (nunca en el callback).
- **FR-1207**: 4 `ParamId` nuevos al FINAL de la lista (ids de plugin y claves de preset estables):
  `sub_level`, `pulse_width`, `lfo_pwm`, `chorus_mode`. Presets antiguos cargan con los valores por defecto.
- **FR-1208**: GUI: SUB y PW en la fila del OSCILLATOR; PWM en el LFO; módulo CHORUS (selector OFF · I · II · I+II)
  en la franja de efectos, que pasa a tres módulos.
- **FR-1209**: CLI `render`: `--sub`, `--pw`, `--lfo-pwm`, `--chorus off|1|2|12`. Plugin: módulos Oscillator / LFO / Chorus.
- **FR-1211**: Forma de onda SAW+PULSE (índice 6, al final de `Waveform::ALL`: presets y automatización estables):
  `SAW_PULSE_MIX_GAIN · (sierra + pulso)`, ambas band-limited; el pulso usa el ciclo de PW + PWM (FR-1203). En el
  borde del ciclo los saltos de sierra y pulso se anulan. CLI: `--waveform saw-pulse`.
- **FR-1210**: Preset de fábrica «Juno Strings» (pulso con PWM lento, chorus II, release largo).

## Fuera de alcance

Niveles independientes de sierra y pulso (SAW+PULSE es la suma a partes iguales, como el Juno), HPF fijo, ruido del BBD.

## Criterios de éxito

- **SC-1201**: Tests: el sub está a la mitad de frecuencia; PW cambia el ciclo de trabajo; el PWM lo mueve; chorus
  decorrelaciona L/R; bypass exacto con OFF; valores por defecto = sonido anterior.
- **SC-1202**: Propiedad: salida finita y acotada con cualquier combinación de parámetros (incluidos los nuevos).
