# Implementation Plan: Servidor MCP de Sinte (020)

**Spec**: [spec.md](spec.md) · **Research**: [research.md](research.md) ·
**Contratos**: [mcp-tools.md](contracts/mcp-tools.md), [cli.md](contracts/cli.md),
[logging-events.md](contracts/logging-events.md)

## Resumen

Crate nuevo `crates/sinte-mcp`, cuarta raíz de composición (Constitución 1.4.0). Binario `sinte-mcp`
que habla MCP por stdio y expone diez herramientas sobre los formatos y el render que ya existen en
`sinte-preset`. Sin audio en vivo ni ventana.

## Contexto técnico

- Rust 1.99.1, edición 2024. Dependencias: `sinte-core`, `sinte-preset`, `anyhow`, `clap`, `hound`,
  `serde_json`, `thiserror`, `tracing`, `tracing-subscriber` (todas ya en el workspace). Dev:
  `assert_cmd`, `tempfile`.
- Sin `tokio`: el bucle lee una línea, la atiende y responde (R1).
- Pruebas: unitarias por módulo, integración con carpetas temporales (los archivos se leen con los
  lectores de `sinte-preset`), e2e con `assert_cmd` sobre el binario.

## Comprobación de la constitución

| Principio | Cómo se cumple |
|-----------|----------------|
| I. Tiempo real | No hay hilo de audio: el render es offline con el motor de siempre. |
| II. Números | Notas a ticks con `f64` y un único cast auditado (`notes.rs`); parámetros saneados con `ParamSpec::sanitize`. |
| III. Seguro por defecto | `forbid(unsafe_code)`; entrada validada en la frontera; escritura limitada a la carpeta, sin borrar ni sobrescribir sin pedirlo; líneas ≤ 1 MiB; renders ≤ 60/300 s; sin dependencias nuevas. |
| IV. Test-first | Tests escritos antes de cada módulo (tasks.md). |
| V. Capas | `sinte-mcp` depende solo de `sinte-core` y `sinte-preset`. |
| VI. Observabilidad | `tracing` a stderr con los eventos de `logging-events.md`. |
| VII. Clean code | `clippy::pedantic`, funciones cortas, constantes con unidad. |
| VIII. Simplicidad | Solo herramientas por stdio; nada de recursos, prompts ni HTTP. |
| IX. Interfaz | No aplica (sin GUI). |

## Estructura

```text
crates/sinte-mcp/
├── Cargo.toml
├── src/
│   ├── main.rs        # CLI, logging, bucle stdio
│   ├── lib.rs
│   ├── protocol.rs    # JSON-RPC + MCP: lectura acotada, saludo, despacho
│   ├── workspace.rs   # carpeta de trabajo: rutas, escritura segura, samples
│   ├── args.rs        # lectura tipada de los argumentos JSON
│   ├── params.rs      # `Params` → parámetros saneados; `list_parameters`
│   ├── notes.rs       # `Note` → ticks
│   ├── render.rs      # proyecto → WAV
│   ├── error.rs       # ToolError
│   └── tools/
│       ├── mod.rs     # registro: nombre, descripción, esquema y función
│       ├── files.rs   # list_files, list_parameters
│       ├── osc.rs
│       ├── drums.rs
│       ├── sampler.rs
│       └── studio.rs
└── tests/
    ├── protocol.rs    # sesión completa contra la biblioteca
    └── cli.rs         # e2e con el binario
```

## Decisiones de bajo nivel

- Mensajes: una línea UTF-8 por mensaje; máximo `MAX_MESSAGE_BYTES` = 1 MiB; una línea más larga se
  descarta hasta el siguiente salto y se responde «Parse error» con `id: null`.
- Respuestas: `serde_json::to_string` (sin saltos de línea) + `\n`, y `flush` tras cada una.
- Errores JSON-RPC: −32700 parse, −32600 petición inválida (incluidos los lotes), −32601 método
  desconocido, −32602 parámetros inválidos (herramienta desconocida o `arguments` que no es objeto).
  Los errores de una herramienta son resultados con `isError: true`.
- Notas: `ticks = round(beats × 960)`, en `f64`; `length` mínimo 1 tick; `MAX_TOOL_NOTES` = 4096 por
  llamada (el formato de proyecto admite 65 536 en total).
- Render: semilla `STUDIO_RENDER_SEED`, bloques de 512 frames, WAV estéreo `f32`, escrito con
  `create_new` salvo `overwrite`. `MAX_INSTRUMENT_RENDER_SECONDS` = 60, `MAX_SONG_RENDER_SECONDS` = 300,
  `MAX_TAIL_SECONDS` = 10, `DEFAULT_TAIL_SECONDS` = 2, `MAX_DRUM_BARS` = 64.
- Proyectos: se construyen con `Project`, `TrackState`, `Sound` y `Clip::new` de `sinte-core`, y se
  guardan con `Project::to_json`, así que cumplen las mismas validaciones que el estudio.
