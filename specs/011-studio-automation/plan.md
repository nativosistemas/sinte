# Implementation Plan: Automatización (011)

| Tema | Decisión | Dónde |
|------|----------|-------|
| Modelo | `AutoTarget` (Synth/Drums/Volume/Pan), `AutoPoint`, `Lane`; carriles dentro de `Arrangement` (UNDO y archivo gratis) | `sinte-core::studio::automation`, `arrangement` |
| Grabación | La GUI muestrea cada frame los parámetros con la marca de edición (`ParamStore::is_editing`, que ya ponen los widgets al arrastrar) mientras `is_recording`; al soltar, `write_automation` (reemplaza el tramo) | `sinte-gui::studio::session` |
| Reproducción | La `Song` lleva los carriles; el motor, en cada `render` con el transporte en marcha, escribe el valor interpolado en el parámetro (atómico) salvo si se está editando y relee los parámetros. Al arrancar, sin suavizado | `sinte-core::studio::engine` |
| Resolución | Un valor por llamada a `render`: 64 frames en vivo (`PROCESS_BLOCK_FRAMES`) y también en la exportación | `sinte-app::studio::render` |
| Archivo | `"automation": [{"track", "target": "sinte:cutoff", "points": [[tick, valor]]}]`, opcional | `sinte-preset::studio::format` |
| GUI | Curvas en los carriles (`timeline::paint_automation`) y botón CLR AUTO | `sinte-gui` |

Constitución: sin dependencias ni `unsafe` nuevos; RT: búsqueda binaria y atómicos, sin reservas; un cast
nuevo `f64 → f32` acotado en `value_at`. Las perillas se ven moverse porque el valor vive en el mismo
`ParamStore` que leen.
