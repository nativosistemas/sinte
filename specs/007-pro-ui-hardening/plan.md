# Implementation Plan: Interfaz profesional y endurecimiento (007)

## Summary

Se reescribe la capa de presentación de `sinte-gui` sobre tres piezas únicas —`theme.rs` (tokens),
`layout.rs` (rejilla) y `widgets/` (controles)— y los módulos pasan a `panels/`. La lógica sin
ventana (`hold`, `keyboard`, `pad`, `format`, `PresetBrowser`) se conserva con sus tests. En el
resto del workspace solo cambian tres puntos: caché de Q en el filtro, pico de salida en las
métricas y E/S de presets.

## Constitution Check

| Principio | Cumplimiento |
|-----------|--------------|
| I. Tiempo real | El pico se acumula con `max` sobre 64 frames en pila y se publica con `fetch_max`: sin alloc, locks ni panics. |
| II. Contratos numéricos | Sin casts nuevos; la caché de Q no altera ningún valor. No se toca el cálculo `f64` del corte. |
| III. Seguro por defecto | FR-630 / FR-631; nombres externos saneados antes de mostrarse (FR-610). |
| IV. Test-first | Geometría, contraste, balística del medidor, iconos y E/S de presets con tests unitarios. |
| V. Modular | La GUI sigue dependiendo solo de `sinte-core` y `sinte-preset`. Un widget por función. |
| VI. Observabilidad | Métrica nueva (pico de salida) por atómicos; el hilo de audio sigue sin logs. |
| VII. Clean code | Tokens en `theme.rs`, constantes de rejilla en `layout.rs`; funciones < 60 líneas. |
| VIII. YAGNI | El medidor es el único elemento nuevo; el resto reordena lo existente. |
| IX. Interfaz (nuevo) | Esta spec lo motiva; ver la enmienda 1.1.0 de la constitución. |

## Decisiones de bajo nivel fijadas

| Tema | Decisión |
|------|----------|
| Lienzo | 960 × 668 unidades de diseño; escala uniforme a la ventana; escala mínima 0,6. |
| Rejilla | Margen 12, separación 8, cabecera 48, título de módulo 24, zona superior 52, fila de perillas 80. Columnas 384 / 276 / 260; filas 176 / 176 / 112 / 112. |
| Perilla | Arco de radio 19, cuerpo 13,5, zona interactiva 44 × 44; etiqueta 11 pt y valor 10,5 pt bajo la perilla. Arco con origen en 0 si `min < 0 < max`. |
| Colores | Solo tokens de `theme.rs`. Acentos: OSC ámbar, FILTER verde, AMP coral, LFO cian, FX violeta. |
| Widgets nativos | Solo el desplegable y el campo de texto de presets son de egui; `theme::apply` les da la misma paleta. |
| Mensajes de preset | Aviso flotante bajo la barra (capa `Tooltip`), 3 s, máximo 72 caracteres. |
| Pico de salida | `EngineMetrics::record_output_peak(l, r)` / `take_output_peak()`; `AtomicU32` con los bits de un `f32 ≥ 0` (el orden de bits coincide con el numérico). Lo lee solo la GUI. |
| Balística | Subida instantánea; caída `10^(−24·dt/20)`; `dt` saturado a 0,25 s. |
| Repintado | 200 ms en reposo; 33 ms con voces activas o medidor visible. |
| Teclado | 22 teclas blancas (3 octavas + C); columna de controles de 128 a la izquierda. |
| Presets | `File::open` → `metadata()` del descriptor → `take(MAX + 1).read_to_string`. Temporal `.{nombre}.json.tmp` con `create_new`. |
| Dependencias | Ninguna nueva. |

## Estructura

```text
crates/sinte-gui/src/
  theme.rs        tokens (color, letra, radios) + contraste WCAG + estilo de egui
  layout.rs       lienzo, rejilla de módulos, DesignRect, Layout (diseño ↔ pantalla)
  widgets/        knob · segmented · button · frame · meter · wave_icon · paint · drive_param
  panels/         header · oscillator · filter · envelope (AMP y FILTER) · lfo · effects · output
  pad.rs          teclado en pantalla (geometría, estado y dibujo)
  preset_bar.rs   PresetBrowser (lógica) + barra en la cabecera
  app.rs          entrada (teclado, ratón, HOLD), composición y política de repintado
```

Eliminados: `widgets/vslider.rs`, `widgets/badge.rs`, `widgets/wave_selector.rs`, `env_panel.rs`,
`filter_panel.rs`, `lfo_panel.rs`, `fx_panel.rs`, `voice_mode.rs` (sustituidos por lo anterior).

## Riesgos

- **Regresión visual no detectable por tests.** Mitigación: tests de geometría (SC-601) y de
  contraste (SC-602) más el smoke de captura (`make smoke`) en CI.
- **PHASE OFS y DETUNE dejan de ser deslizadores.** Decisión deliberada (FR-603): mismo parámetro,
  mismo rango, mismo gesto que el resto.
