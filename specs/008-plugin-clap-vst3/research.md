# Research: Plugin CLAP / VST3 (008)

## Dependencias nuevas (todas de crates.io, MIT OR Apache-2.0)

| Crate | Para qué | Alternativas descartadas |
|-------|----------|--------------------------|
| `clack-plugin`, `clack-extensions` 0.2 | API CLAP con envoltorios seguros: el crate no escribe `unsafe`. | `clap-sys` a mano (todo `unsafe`); `nih-plug` (no está en crates.io: `deny.toml` prohíbe orígenes git). |
| `clap-wrapper` 0.3 | VST3 envolviendo el CLAP; incluye el SDK VST3 (MIT desde la 3.8) y se compila con `cc`, sin CMake. | Crate `vst3` a mano (una segunda implementación completa del plugin, toda `unsafe`). |
| `egui-baseview` 0.9 (+ `baseview` 0.4) | Ventana hija dentro de la del DAW con la misma versión de egui (0.37). `eframe`/`winit` no pueden incrustarse. | Sin editor (solo la interfaz genérica del DAW): se pierde el panel. |
| `clack-host` 0.2 (solo tests) | Anfitrión real en proceso para los tests de contrato. | Validadores externos (`clap-validator`, `pluginval`): no están en crates.io. |

## Licencia BSL-1.0

`egui-baseview` usa `copypasta`, que en Windows depende de `clipboard-win` y `error-code` (Boost Software
License 1.0). Es permisiva y aprobada por la OSI, sin obligaciones para binarios; se añade a la lista de
`deny.toml`. No afecta a Linux ni a macOS.

## `unsafe`

`clack_export_entry!` y `export_vst3!` generan símbolos `#[no_mangle]` y funciones `extern "C"` con
`#[allow(unsafe_code)]`, incompatible con `forbid`. Solución mínima: `deny` en este crate (un `unsafe` propio
sigue sin compilar) y enmienda 1.2.0 del Principio III.

## Verificación hecha y pendiente

- Hecho: tests de contrato con `clack-host`; carga del binario empaquetado desde un proceso externo (entradas
  CLAP y fábrica VST3); editor incrustado en una ventana X11 (abrir, redimensionar, cerrar, reabrir).
- Pendiente (necesita un DAW y las otras plataformas): prueba manual en un anfitrión real, y build/arranque en
  Windows y macOS.
