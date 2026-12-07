# Implementation Plan: Filtro resonante (002)

## Summary

Se añade `sinte-core/src/filter.rs` (SVF TPT de Zavalishin/Simper, estéreo, con suavizado y fundido de
modos) y una segunda `AdsrEnvelope` en el motor. Cadena por muestra:
`oscilador → filtro (L, R) → saturación suave → envolvente de amplitud → volumen · pan → saneado`.

## Decisiones de bajo nivel fijadas

| Tema | Decisión |
|------|----------|
| Topología | SVF trapezoidal (TPT): estable bajo modulación rápida, entrega LP/BP/HP a la vez. |
| Tipos | Muestras y estado `f32`; corte y `g = tan(π·fc/fs)` en `f64`, cast a `f32` en una única función auditada (`svf_gain`). |
| Coeficientes | Se recalculan solo si cambian las octavas efectivas o la Q (caché exacta). |
| Suavizado | `Smoother` existente: `log2(cutoff)`, resonancia, ENV AMT, KEY TRK y los 3 pesos de modo. |
| Denormales | Los integradores se anulan por debajo de `FILTER_DENORMAL_FLOOR`. |
| Estado | Se reinicia al disparar una nota desde silencio (como la fase). |
| Parámetros | 9 `ParamId` nuevos añadidos **al final** (índices previos estables); `ParamId::COUNT = 23`. |
| Dependencias | Ninguna nueva. |
| GUI | `DESIGN_HEIGHT` 550 → 630; franja `filter_panel` en y = 430..510; el pad baja 80 unidades. |

## Constitution Check

- I (RT): el filtro no reserva, no bloquea y no tiene caminos de panic; probado en `properties.rs`.
- II (numérico): frecuencia en `f64`, un único cast documentado.
- IV (TDD): tests unitarios del SVF y del mapeo de parámetros, integración en `engine_render.rs`.
- V (SOLID): `filter.rs` es un módulo con una única responsabilidad; el motor solo lo orquesta.
- VIII (YAGNI): solo 12 dB/oct y tres modos.
