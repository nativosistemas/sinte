# Implementation Plan: LFO (004)

## Summary

`sinte-core/src/lfo.rs` (`Lfo`, `LfoWave`) avanzado una vez por muestra en `Engine::advance_globals`.
La salida suavizada alimenta: el pitch global (vibrato), la ganancia global (trémolo) y un desplazamiento
en octavas que `VoiceContext` pasa a `StereoFilter::process` (nuevo argumento `mod_octaves`).

## Decisiones de bajo nivel fijadas

| Tema | Decisión |
|------|----------|
| Fase | `Phase` Q0.32 + `increment_for` (ya admite < 1 Hz); vuelta de ciclo = desborde. |
| S&H | Nuevo valor en cada vuelta de fase, del `Noise` compartido (determinista con la semilla); solo consume ruido en modo S&H. |
| Suavizado | `Smoother` de 2 ms sobre la salida; 10 ms (`PARAM_SMOOTHING_MS`) sobre las profundidades. |
| Parámetros | 5 `ParamId` nuevos al final; `ParamId::COUNT = 29`. |
| GUI | `DESIGN_HEIGHT` 630 → 710; franja `lfo_panel` en y = 510..590; el pad baja 80. |
| Dependencias | Ninguna nueva. |
