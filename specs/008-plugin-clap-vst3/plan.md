# Implementation Plan: Plugin CLAP / VST3 (008)

## Summary

`sinte-plugin` es una segunda raíz de composición: une `sinte-core` (motor), `sinte-preset` (estado) y
`sinte-gui` (panel) con el DAW mediante `clack` (CLAP). `clap-wrapper` añade los símbolos VST3 al mismo binario.
El panel deja de depender de `eframe` (feature `standalone`) para poder vivir en la ventana del anfitrión.

## Constitution Check

| Principio | Estado |
|-----------|--------|
| I. Tiempo real | `process`/`flush` solo usan atómicos, la cola `rtrb` y búferes en pila. Los cerrojos (`panel_queue`) solo en `activate`/`deactivate` y en el hilo de la interfaz. |
| II. Numérico | Casts con pérdida solo en `to_f32`, `sample_rate_hz`, `midi_velocity`, `budget_ns` (plugin) y `to_pixels` (editor), documentados y testeados. |
| III. Seguro | **Enmienda 1.2.0**: `sinte-plugin` usa `unsafe_code = "deny"` en vez de `forbid` porque las macros de exportación llevan su `allow`. El crate no escribe ningún `unsafe`. Entrada del anfitrión saneada (FR-804). |
| IV. Test-first | Unitarios (puros) + contrato con anfitrión real en proceso. |
| V. Capas | `sinte-core` ← `sinte-preset`, `sinte-gui` ← `sinte-plugin`. No depende de `sinte-audio` ni de `sinte-app`. |
| VI. Observabilidad | El hilo de audio publica `EngineMetrics`; el plugin no registra logs (no es dueño del proceso). |
| VIII. YAGNI | Ver «Fuera de alcance» de la spec. |
| IX. Interfaz | El editor reutiliza `SinteApp` tal cual: mismo tema, rejilla, widgets e interacción. |

## Decisiones de bajo nivel fijadas

| Tema | Decisión |
|------|----------|
| Marco CLAP | `clack-plugin` + `clack-extensions` 0.2 (envoltorios seguros sobre `clap-sys`). Extensiones: audio-ports, note-ports, params, state, gui. |
| VST3 | `clap-wrapper` 0.3 (`export_vst3!`), feature `vst3` (por defecto; requiere compilador C++). |
| Tipo de crate | `cdylib` + `rlib` (el `rlib` permite los tests de integración en proceso). |
| Ids | Plugin `rs.sinte.sinte`; parámetro = `ParamId::index()`; puertos = 0. Nunca cambian. |
| Valor del anfitrión | Continuo: `ParamSpec::normalize`/`denormalize` (`0..1`). Discreto: valor entero, `IS_STEPPED` (+ `IS_ENUM` en listas e interruptores). |
| Bloque | Tramos entre eventos (`InputEvents::batch`), cada uno renderizado en bloques de 64 frames en pila. |
| Hilos | `SinteShared` (atómicos + cola) · `SinteMainThread` (editor en `RefCell`) · `SinteAudio` (motor). |
| Notas del panel | Una cola `rtrb`: productor en `Arc<Mutex<_>>` (solo hilo de interfaz), consumidor prestado al procesador entre `activate` y `deactivate`. |
| Panel → anfitrión | `HostSync`: último valor conocido por el anfitrión (`AtomicU32` por parámetro) + máscara de gestos; `ParamStore` gana una máscara de edición (`begin_edit`/`end_edit`). |
| Estado de proceso | Siempre `ProcessStatus::Continue`: el panel puede tocar notas sin eventos del DAW. |
| Velocidad | CLAP `0..1` → MIDI `1..=127` (el motor aún no la usa). |
| Estado | `sinte_preset::to_json` / `from_json`; lectura limitada a `MAX_PRESET_BYTES + 1`. |
| Editor | `egui-baseview` 0.9 (OpenGL) sobre `baseview` 0.4; tamaño base 960 × 668; escala 0,6–4. |
| MIDI | `parse_midi` se mueve a `sinte-core::midi` (función pura); `sinte-audio` la reexporta. |
| GUI | `sinte-gui`: `eframe` opcional (feature `standalone`, por defecto); `SinteApp::show` y `release_all_notes` públicos; `GuiContext.notes` pasa a `Box<dyn NoteSink + Send>`; `egui` con `default_fonts` explícito. |
| Empaquetado | `scripts/bundle-plugin.sh` (bash, las tres plataformas). |
| Licencias | Se admite `BSL-1.0` en `deny.toml` (ver `research.md`). |
