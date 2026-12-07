# Plan: Sub-oscilador, PWM y chorus (012)

## Diseño

- `oscillator.rs`: dos acumuladores Q0.32 más para el sub (incremento / 2); `next` devuelve oscilador y sub.
- `waveform.rs`: `Pulse` acota su salida a ±1,1 (con ciclos estrechos y `dt` grande los dos residuos se suman).
  El motor construye en la pila un `Pulse { duty }` por muestra cuando la onda es PULSE (sin reservas).
- `voice.rs`: `VoiceContext` gana `sub_level`; la voz mezcla y normaliza antes del filtro.
- `engine.rs`: suavizadores de SUB y PW; `LfoSection` gana la profundidad PWM.
- `chorus.rs` (nuevo): línea circular por canal (interpolación lineal), LFO triangular propio, rate/profundidad/
  centro suavizados al cambiar de modo, paso bajo de un polo en el húmedo, mezcla `m` suavizada.
- `effects.rs`: CHORUS antes del DELAY.

## Decisiones de bajo nivel

- Constantes nuevas en `constants.rs` con unidad: `MIN_PULSE_DUTY`, `MAX_PULSE_DUTY`, `MAX_PWM_SWING`,
  `SUB_MIX_NORMALIZE`, `CHORUS_*`.
- Sin dependencias nuevas. Sin `unsafe`. El callback no reserva.
- GUI: la franja de efectos se divide en tres (`FX_W`); las perillas de efectos usan celdas de 96.
