# Implementation Plan: Efectos (006)

## Summary

`sinte-core/src/delay.rs` (`StereoDelay`), `reverb.rs` (`Reverb`, Freeverb) y `effects.rs` (`Effects`: cadena,
parámetros suavizados, bypass). El motor los aplica tras sumar las voces y antes del limitador, y sigue
renderizando mientras haya cola aunque no queden voces.

## Decisiones de bajo nivel fijadas

| Tema | Decisión |
|------|----------|
| Búferes | `Vec<f32>` reservados en `Engine::new` (`Engine` no se clona en el hilo de audio). Indexado con `get`/`get_mut`. |
| Delay | Línea circular de `MAX_DELAY_MS` + 2 muestras; lectura con interpolación lineal; tiempo suavizado 60 ms. |
| Reverb | Freeverb (Jezar, dominio público): `roomsize = SIZE·0,28 + 0,7`, `damp = DAMP·0,4`, ganancia de entrada 0,015, húmedo ·3. |
| Silencio | Contador de muestras con `|salida| < 1e-6`; silencio tras la longitud de la línea más larga. |
| Denormales | Estados de filtro y búferes anulados por debajo de `FILTER_DENORMAL_FLOOR`. |
| Parámetros | 6 `ParamId` nuevos al final; `ParamId::COUNT = 35`. |
| GUI | `DESIGN_HEIGHT` 710 → 790; franja `fx_panel` en y = 590..670; el pad baja 80. |
| Dependencias | Ninguna nueva. |
