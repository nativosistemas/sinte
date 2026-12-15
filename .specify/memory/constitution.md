<!--
Sync Impact Report
- Version: 1.3.4 → 1.4.0 (MINOR: nueva raíz de composición)
- Principios modificados: V. Arquitectura Modular y SOLID (cuarta raíz de composición `sinte-mcp`)
- Secciones modificadas: ninguna más
- Motivo: servidor MCP para que un asistente cree presets, kits y proyectos y los renderice a WAV
  (specs/020-mcp-server)
- Plantillas revisadas: plan-template.md ✅, spec-template.md ✅, tasks-template.md ✅ (sin cambios)
- TODOs pendientes: ninguno

Historial
- 1.4.0 (2026-12-15): cuarta raíz de composición `sinte-mcp`, servidor MCP sobre archivos (specs/020-mcp-server).
- 1.3.4 (2026-12-15): el gate de build release corre en Linux y Windows; macOS solo en el release.
- 1.3.3 (2026-12-15): la plataforma web cubre también Sinte Studio (specs/018-web-studio).
- 1.3.2 (2026-12-15): la plataforma web cubre también Sinte Sampler (specs/017-web-sampler).
- 1.3.1 (2026-12-15): la plataforma web cubre Sinte Osc y Sinte Drums (specs/016-web-drums).
- 1.3.0 (2026-12-14): tercera raíz de composición `sinte-web` y plataforma web `wasm32` (specs/015-web-wasm).
- 1.2.0 (2026-11-14): excepción de `unsafe` para `sinte-plugin` y segunda raíz de composición (specs/008-plugin-clap-vst3).
- 1.1.0 (2026-11-12): principio IX. Interfaz Coherente y Accesible (specs/007-pro-ui-hardening).
- 1.0.0 (2026-11-05): principios I–VIII, Restricciones Técnicas, Flujo de Trabajo, Gobernanza.
-->

# Sinte Constitution

Constitución del sintetizador **Sinte**, escrito en Rust. Este documento es la fuente
de verdad para cualquier persona o agente de IA que trabaje en el repositorio. Ningún
agente puede improvisar decisiones de bajo nivel (búferes de audio, hilos, tipos
numéricos, dependencias) que contradigan lo aquí escrito o lo fijado en `specs/*/plan.md`.

## Core Principles

### I. Seguridad en Tiempo Real del Hilo de Audio (NO NEGOCIABLE)

El callback de audio es código de tiempo real duro. Dentro de él, y en cualquier
función alcanzable desde él (`process`, `render`, `next_sample`, …):

- PROHIBIDO reservar o liberar memoria (`Vec::push`, `Box::new`, `String`, `format!`, `clone` de colecciones).
- PROHIBIDO tomar locks (`Mutex`, `RwLock`), hacer E/S, emitir logs (`tracing::*`) o llamar a syscalls bloqueantes.
- PROHIBIDO cualquier camino de `panic!` explícito: nada de `unwrap`, `expect`, indexado sin comprobar
  ni división por valores no validados.
- La comunicación entre hilos se hace EXCLUSIVAMENTE con atómicos (parámetros) y una cola
  SPSC sin locks de capacidad fija (eventos de nota).
- Todo búfer usado por el motor se dimensiona ANTES de arrancar el stream.

*Razón*: una sola reserva o lock en el hilo de audio provoca glitches audibles (xruns) no deterministas.

### II. Contratos Numéricos Explícitos

Los tipos numéricos están fijados por la especificación y no se eligen ad hoc:

- Muestras de audio: `f32`, rango nominal `[-1.0, 1.0]`, entrelazado estéreo `L,R`.
- Acumulador de fase: `u32` en punto fijo Q0.32 (desborde natural = vuelta de ciclo).
- Cálculo de frecuencia/incremento de fase: `f64`; conversión a `u32` en un único punto auditado.
- Parámetros de usuario: el tipo y rango exactos definidos en `data-model.md`; los valores
  `NaN`/`±inf` se rechazan y los valores fuera de rango se saturan (clamp) en la frontera.
- Las conversiones `as` con pérdida solo se permiten en funciones dedicadas, documentadas y testeadas
  (lints `clippy::cast_*` activados).

### III. Seguro por Defecto (Secure Coding)

- `#![forbid(unsafe_code)]` en todos los crates del workspace. Excepciones requieren enmienda.
  Única excepción (v1.2.0): `sinte-plugin` usa `unsafe_code = "deny"`, porque las macros que exportan
  los símbolos C del plugin (`clack_export_entry!`, `clap_wrapper::export_vst3!`) llevan su propio
  `allow`. El crate sigue sin poder escribir `unsafe` propio: cualquier `#[allow(unsafe_code)]`
  escrito a mano en él requiere otra enmienda.
- Toda entrada externa (CLI, MIDI, GUI, ficheros) se valida en la frontera y se convierte a
  tipos de dominio que no pueden representar estados inválidos ("parse, don't validate").
- Límites explícitos de recursos: duración máxima de render, frecuencia de muestreo en lista blanca,
  capacidad fija de colas. Nada de crecimiento ilimitado controlado por el usuario.
- Errores con tipos (`thiserror`) en librerías; `anyhow` solo en el binario. Nunca se filtran
  rutas ni datos internos innecesarios en mensajes de error al usuario.
- Cadena de suministro: `Cargo.lock` versionado, toolchain fijada (`rust-toolchain.toml`),
  `cargo-deny` (licencias, advisories, orígenes, duplicados) y `cargo-audit` bloquean el merge.
- No hay secretos en el repositorio; el escaneo de secretos corre en CI.

### IV. Test-First y Pirámide de Pruebas (NO NEGOCIABLE)

- TDD: el test se escribe primero, se observa fallar (Red), se implementa (Green) y se refactoriza (Refactor).
- Pirámide objetivo: ~70 % unitarios (DSP puro, sin E/S), ~20 % integración (motor completo
  renderizado offline, contratos entre crates), ~10 % end-to-end (binario CLI, smoke de GUI).
- Tests de propiedades (`proptest`) para invariantes DSP: salida finita y acotada para
  cualquier combinación válida de parámetros.
- Todo el DSP es testeable sin dispositivo de audio: el motor se ejecuta offline.
- Cobertura mínima de líneas en `sinte-core`: 85 %. Un PR no puede bajarla.

### V. Arquitectura Modular y SOLID

- Workspace en capas con dependencias en una sola dirección:
  `sinte-core` ← `sinte-audio`, `sinte-gui` ← `sinte-app` (raíz de composición).
  `sinte-plugin` es una segunda raíz de composición (el DAW hace de backend de audio y de ventana):
  depende de `sinte-core`, `sinte-preset` y `sinte-gui`, nunca de `sinte-audio` ni de `sinte-app`.
  `sinte-web` es la tercera raíz de composición (el navegador hace de sistema): depende de
  `sinte-core`, `sinte-preset`, `sinte-audio` y `sinte-gui`, nunca de `sinte-app` ni de `sinte-plugin`.
  Sus dependencias de navegador (`wasm-bindgen`, `web-sys`, …) solo se compilan para `wasm32` y no
  llegan a los builds nativos.
  `sinte-mcp` es la cuarta raíz de composición (un asistente con MCP hace de usuario): un binario
  sin audio ni ventana que trabaja sobre archivos; depende solo de `sinte-core` y `sinte-preset`,
  nunca de `sinte-audio`, `sinte-gui`, `sinte-app`, `sinte-plugin` ni `sinte-web`. Solo escribe
  dentro de su carpeta de trabajo y nunca borra archivos del usuario.
- `sinte-core` no depende de ningún crate de E/S, GUI ni audio del sistema.
- **S**: cada módulo tiene una única responsabilidad (fase, forma de onda, pitch, suavizado, envolvente…).
- **O**: nuevas formas de onda o backends se añaden implementando traits, no editando `match` dispersos.
- **L**: toda implementación de un trait cumple su contrato documentado y sus tests de contrato.
- **I**: traits pequeños (`NoteSink`, `ParamSource`, `AudioBackend`).
- **D**: la GUI y el backend de audio dependen de abstracciones del core, nunca entre sí.

### VI. Observabilidad (Monitoreo y Logging)

- Logging estructurado con `tracing`; formato `pretty` o `json` seleccionable; nivel por `RUST_LOG`.
- El hilo de audio NO registra logs: publica métricas en atómicos (`EngineMetrics`: callbacks,
  frames, xruns, carga DSP, pico de duración de callback). Un hilo monitor no-RT las lee y las
  registra periódicamente, emitiendo `WARN` si la carga DSP supera el 80 %.
- Eventos de ciclo de vida (dispositivo elegido, sample rate, tamaño de búfer, errores de stream)
  se registran con campos estructurados.

### VII. Clean Code y Refactorización Constante

- `cargo fmt` y `cargo clippy --all-targets -- -D warnings` (con `clippy::pedantic`) son obligatorios.
- Funciones cortas (objetivo < 40 líneas), nombres del dominio, sin números mágicos: las constantes
  viven en módulos de constantes con su unidad en el nombre (`MAX_RENDER_SECONDS`, `DECLICK_ATTACK_MS`).
- Cada tarea termina con un paso explícito de refactorización con los tests en verde.
- Documentación `///` obligatoria en todo ítem público (`#![warn(missing_docs)]`).

### VIII. Simplicidad (YAGNI)

- Se implementa solo lo especificado. Ampliaciones (más osciladores, presets, plugin VST/CLAP)
  requieren una nueva especificación en `specs/`.

### IX. Interfaz Coherente y Accesible

La interfaz se construye con un único sistema de diseño; ningún módulo inventa el suyo:

- **Un tema**: todo color, tamaño de letra y radio es un token de `sinte-gui/src/theme.rs`.
  Contraste comprobado por tests: texto ≥ 4,5:1 y elementos gráficos ≥ 3:1 (WCAG 2.1 AA).
- **Una rejilla**: toda posición deriva de `sinte-gui/src/layout.rs`. Los módulos siguen el flujo
  de señal (fuente → filtro → amplificador → efectos) con sus moduladores junto a lo que modulan.
- **Un juego de widgets**: perilla, control segmentado, botón, marco y medidor. Una función nueva
  reutiliza un widget existente; un widget nuevo requiere justificarlo en el `plan.md` de su spec.
- **Una interacción**: arrastre vertical, `Shift` = fino, rueda, doble clic o `Ctrl`/`Cmd` + clic =
  valor por defecto. Todo control muestra siempre su valor con su unidad.
- **Verificable**: un test comprueba que cada parámetro tiene exactamente un control, que ningún
  control se solapa con otro y que su zona interactiva mide al menos 24 × 24 unidades de diseño.
- **Sin trabajo en reposo**: la ventana solo se repinta rápido mientras algo se mueve.

*Razón*: una interfaz que crece franja a franja acaba con estilos y gestos distintos en cada
módulo; las reglas comprobadas por tests evitan que vuelva a ocurrir.

## Restricciones Técnicas

- Lenguaje: Rust stable (versión fijada en `rust-toolchain.toml`), edición 2024.
- Audio: `cpal`; GUI: `egui`/`eframe`; colas RT: `rtrb`; logging: `tracing`; CLI: `clap`.
- Plugin: CLAP con `clack`; VST3 con `clap-wrapper`; editor con `egui-baseview`.
- Añadir una dependencia nueva requiere justificación en `research.md` y pasar `cargo-deny`.
- Plataformas objetivo: Linux (ALSA/PulseAudio/PipeWire), Windows (WASAPI), macOS (CoreAudio) y,
  para Sinte Osc, Sinte Drums, Sinte Sampler y Sinte Studio, navegadores con WebAssembly
  (`wasm32-unknown-unknown`, Web Audio vía `cpal`, build con `wasm-bindgen-cli`).

## Flujo de Trabajo y Quality Gates

1. Toda funcionalidad nace como `specs/NNN-nombre/spec.md` (`/speckit-specify`), pasa por
   `/speckit-clarify` si hay ambigüedades, `/speckit-plan`, `/speckit-tasks`, `/speckit-analyze`
   y solo entonces `/speckit-implement`.
2. Gates de CI (todos bloqueantes): formato, clippy, tests (unit + integración + e2e), doc-tests,
   cobertura, `cargo-deny`, `cargo-audit`, escaneo de secretos, build release en Linux/Windows.
   macOS sigue siendo plataforma objetivo, pero no es gate de CI: solo se compila al publicar una release.
3. Las releases publican binarios con SBOM (CycloneDX) y checksums SHA-256.
4. Dependabot mantiene actualizadas dependencias y acciones de GitHub.

## Governance

- Esta constitución prevalece sobre cualquier otra práctica o sugerencia de un agente.
- Las enmiendas requieren PR que modifique este archivo, explique el motivo, incremente la versión
  (SemVer: MAJOR = principio eliminado/redefinido, MINOR = principio/sección nueva, PATCH = redacción)
  y actualice las plantillas afectadas.
- Toda revisión de código verifica el cumplimiento; la complejidad no justificada se rechaza.
- Guía operativa para agentes: `CLAUDE.md` en la raíz del repositorio.

**Version**: 1.4.0 | **Ratified**: 2026-11-05 | **Last Amended**: 2026-12-15
