# Data Model: Servidor MCP de Sinte (020)

No hay formatos de archivo nuevos: el servidor escribe `sinte-preset`, `sinte-drums-kit`,
`sinte-sampler-preset` y `sinte-studio-project` v1, y WAV estéreo `f32`.

## Entidades del servidor

- **Workspace** (`workspace.rs`): carpeta de trabajo canónica. Da la ruta de cada tipo de archivo a
  partir de un `Name` validado, escribe sin sobrescribir salvo que se pida, resuelve `SoundRef`
  (carpeta, luego fábrica) y valida rutas de samples.
- **ToolCall**: nombre + objeto de argumentos. El registro (`tools/mod.rs`) tiene, por herramienta,
  nombre, descripción, esquema JSON de entrada y función `fn(&Workspace, &Map) -> Result<Value, ToolError>`.
- **ToolError**: mensaje para el usuario, en español y sin rutas de fuera de la carpeta.
- **NoteSpec** (`notes.rs`): `{note: Note, offset: ticks, length: ticks, velocity: 1–127}` →
  `ClipNote`.
- **RenderSpec** (`render.rs`): `Project` + frames totales + frecuencia + nombre del WAV + `overwrite`.

## Estados de la sesión

`esperando saludo` → (`initialize`) → `lista`. Las peticiones de herramientas antes del saludo se
atienden igual (los clientes siempre saludan primero; no hace falta rechazarlas).
