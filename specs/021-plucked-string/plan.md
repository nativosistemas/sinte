# Plan: Cuerda pulsada (021)

## Diseño

- `string.rs` (nuevo, `sinte-core`): `PluckedString` (un canal) y `StereoString` (L/R con la misma púa).
  Cada canal: línea circular `Vec<f32>` reservada en `new`, índice de escritura, retardo entero `N`, paso todo de
  primer orden (coeficiente `a = (1 − Δ) / (1 + Δ)`, `Δ ∈ [0,5, 1,5)`), promedio de dos puntos `c`, ganancia
  `g`. `tune(f, tone)` calcula `N`, `Δ`, `c` y `g` en `f64`; solo se llama cuando cambia la afinación o TONE.
  `pluck(from_silence)` arma la púa; `next(excitation)` avanza una muestra.
- El retardo de fase del promedio en la fundamental se resta del periodo para afinar:
  `θ(ω) = atan2(c·sen ω, (1 − c) + c·cos ω)`, retardo `θ / ω`.
- `waveform.rs`: `Pluck` implementa `Shape` devolviendo silencio (la cuerda tiene estado y vive en la voz;
  el oscilador sigue avanzando para el SUB).
- `voice.rs`: `VoiceContext` gana `pluck_tone: Option<f32>` (Some solo con PLUCK) y `tone_moving`. La voz recuerda
  que tiene una púa pendiente desde `start` y la dispara en la primera muestra con PLUCK.
- `engine.rs`: suavizador de TONE; `Globals` gana TONE y si se mueve.
- Ruido de la púa: el `Noise` del motor (determinista con la semilla).

## Decisiones de bajo nivel

- Constantes nuevas en `constants.rs` con unidad: `PLUCK_MIN_HZ`, `PLUCK_DAMPING_DARK`, `PLUCK_DAMPING_BRIGHT`,
  `PLUCK_DECAY_DARK_S`, `PLUCK_DECAY_BRIGHT_S`, `PLUCK_PICK_DARK`, `PLUCK_PICK_BRIGHT`, `PLUCK_LIMIT`,
  `PLUCK_OUTPUT_GAIN`, `DEFAULT_PLUCK_TONE`.
- Muestras de la línea en `f32`; afinación y coeficientes en `f64`, convertidos a `f32`/`usize` en una función
  dedicada de `string.rs` con su `allow` local y su test (como `chorus.rs`).
- Memoria: `2 · ⌈fs / 20 Hz⌉` muestras por voz (unos 19 KB a 48 kHz; 8 voces ≈ 150 KB por motor).
- Sin dependencias nuevas. Sin `unsafe`. El callback no reserva: la púa vacía la línea con `fill(0.0)`.
- GUI (Principio IX, sin widgets nuevos): columnas `COL1_W` 384 → 412, `COL2_W` 276 → 256, `COL3_W` 260 → 252.
  Nueve perillas de 44 en 396 de ancho útil. El selector WAVE pasa a 8 segmentos (`WAVES_W` 280 → 304).
  El icono de PLUCK es una oscilación que se apaga.
- La cuerda hace crecer cada voz unos 150 bytes. El motor del estudio guardaba sus 8 ranuras (cada una con
  motores de Osc, Drums y Sampler) en un arreglo dentro del struct, y en un build de depuración sus copias en
  la pila ya rozaban el 1 MB del hilo principal de Windows; con la cuerda lo pasaban. Las ranuras pasan al
  montón (`Box<[Slot]>`, una reserva más en `StudioEngine::new`); el render del estudio corre ahora con
  menos de 600 KB de pila.
