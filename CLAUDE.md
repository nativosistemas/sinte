# Guía para agentes (Claude Code)

Este repositorio sigue **Spec-Driven Development** con Spec Kit. Antes de escribir código:

1. Lee `.specify/memory/constitution.md`: sus principios son **no negociables**.
2. Lee la feature activa (`.specify/feature.json` → `specs/NNN-*/`): `spec.md`, `plan.md`,
   `data-model.md`, `contracts/` y `tasks.md`.
3. Trabaja tarea a tarea de `tasks.md`, en orden, con TDD (test rojo → verde → refactor) y marca `[x]`.

## Decisiones que NO puedes improvisar

Están fijadas en `plan.md` → "Decisiones de bajo nivel". En particular:

- Muestras `f32`; fase `u32` Q0.32; frecuencia en `f64`; casts solo en `phase.rs`/`param_store.rs`.
- Callback de audio: sin alloc, locks, logs, E/S ni `unwrap`/`expect`/indexado sin comprobar.
- GUI/MIDI → audio solo por `ParamStore` (atómicos) y colas `rtrb` (una por productor).
- Dependencias: `sinte-core` no depende de E/S, audio ni GUI. Nueva dependencia ⇒ justificar en `research.md`.
- GUI (Principio IX): colores y tamaños solo desde `theme.rs`, posiciones solo desde `layout.rs`,
  controles solo de `widgets/`; todo control nuevo se añade al `hit_rects()` de su módulo.
- Plugin (spec 008): `sinte-plugin` no escribe `unsafe` (solo las macros de exportación); todo lo que
  llega del DAW se sanea en `params.rs`; `process` cumple las mismas reglas que el callback de audio.
- Web (specs 015 a 018 y 024): `sinte-web` es la raíz de composición del navegador, con un binario
  por programa (`sinte-osc-web`, `sinte-drums-web`, `sinte-sampler-web`, `sinte-studio-web`,
  `sinte-voz-web`) y el
  arranque común en `web/start.rs`; los WAV del usuario llegan por la API de archivos
  (`web/files.rs` → `SampleLoader::load_bytes`); el render del estudio vive en
  `sinte_preset::studio::render`, compartido con `sinte-app`; sus
  dependencias de navegador van solo en `[target.'cfg(target_arch = "wasm32")'.dependencies]` y la
  parte pura (`lib.rs`) se prueba en nativo. En código que compile para `wasm32`, el tiempo sale de `web-time`, no de `std::time`.
- MCP (spec 020): `sinte-mcp` es la raíz de composición del servidor MCP (stdio, JSON-RPC sobre
  `serde_json`, sin SDK); depende solo de `sinte-core` y `sinte-preset`. Toda escritura pasa por
  `Workspace` (`workspace.rs`): nombres con `validate_name`, nada fuera de la carpeta de trabajo,
  nada se sobrescribe sin `overwrite` y nunca se borra un archivo del usuario. Todo render usa el
  motor del estudio (`sinte_preset::studio::render`). Herramienta nueva ⇒ entra en
  `contracts/mcp-tools.md` y en `TOOLS` (`tools/mod.rs`).
- Cualquier cambio de estas reglas requiere enmendar la constitución o crear una nueva spec.

## Comandos

```bash
make fmt lint test        # obligatorio antes de dar una tarea por terminada
make cov deny audit       # gates de CI
cargo run -p sinte-app -- render --note 69 out.wav   # validación headless
make plugin               # bundles CLAP + VST3 en target/plugins
make mcp                  # servidor MCP en target/release/sinte-mcp (spec 020)
make web                  # Sinte en el navegador en target/web: osc/, drums/, sampler/, studio/, voz/ (specs 015-018, 024)
```

## Estilo

- Código e identificadores en inglés; documentación y mensajes al usuario en español.
- Constantes con unidad en el nombre (`DECLICK_RELEASE_MS`) en `sinte-core/src/constants.rs`.
- Eventos de log con nombre estable según `contracts/logging-events.md`.
