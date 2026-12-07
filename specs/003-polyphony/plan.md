# Implementation Plan: Polifonía (003)

## Summary

Se extrae el estado por nota del motor a `sinte-core/src/voice.rs` (`Voice`). `Engine` conserva lo
global (suavizadores de pitch/fase/pan/volumen, ruido, pila mono) y un array fijo `[Voice; MAX_VOICES]`.
Cadena: `Σ voces (oscilador → filtro → amp env) · volumen · ganancia de voz · pan → limitador → saneado`.

## Decisiones de bajo nivel fijadas

| Tema | Decisión |
|------|----------|
| Voces | Array fijo `[Voice; MAX_VOICES]`, creado en `Engine::new` (nunca en el callback). |
| Edad | Contador `u64` monótono por Note On (no desborda en la práctica). |
| MONO | Usa solo la voz 0 y la `NoteStack` existente: comportamiento y nivel idénticos a 001/002. |
| Ruido | Un único `Noise` compartido por las voces (determinista con la semilla). |
| Limitador | `shaper::soft_knee` compartido con la saturación del filtro. |
| Métrica | `Engine::active_voices()`; el procesador la publica en `EngineMetrics` (atómico). |
| HOLD | Vive en la GUI (no RT): en POLY guarda un conjunto de notas retenidas. |
| Dependencias | Ninguna nueva. |
