# Research: Servidor MCP de Sinte (020)

## R1. Biblioteca MCP: implementación propia sobre `serde_json`

**Decisión**: implementar el subconjunto de MCP que usa un servidor de herramientas por stdio
(`initialize`, `notifications/*`, `ping`, `tools/list`, `tools/call`) en `sinte-mcp/src/protocol.rs`,
con `serde_json`, que ya está en el workspace. Ninguna dependencia nueva.

**Alternativas**:

- **`rmcp` 3.15 (SDK oficial de Rust)**, con solo `server`, `transport-io` y `macros`: trae 134 crates
  (Tokio, `tokio-util`, `futures`, `schemars`, `jiff`, `indexmap`, macros procedurales, …) para un
  servidor que atiende un mensaje cada vez y no necesita un runtime asíncrono. Más superficie para
  `cargo-deny`/`cargo-audit` y para Dependabot, y compilación más lenta. Rechazada por el Principio III
  (cadena de suministro) y el VIII (simplicidad), no por calidad: si una etapa futura necesita
  transporte HTTP, recursos o cancelación, `rmcp` es la opción natural y el cambio queda dentro de
  `protocol.rs`.
- **Otros crates no oficiales**: menos mantenidos que `rmcp`; mismo problema de árbol.

**Riesgo y mitigación**: hablar mal el protocolo. Se mitiga con tests del saludo, la negociación de
versión, `tools/list`, `tools/call` y los errores JSON-RPC (contra los ejemplos de la especificación
de MCP), un test e2e que arranca el binario y, a mano, una sesión con el cliente MCP oficial de Python.

## R2. Render: el motor de Sinte Studio para los cuatro programas

**Decisión**: todo render pasa por `sinte_preset::studio::render::render_project`. `osc_render` y
`sampler_render` arman un proyecto de una pista con un clip que contiene las notas; `drums_render`, un
proyecto de una pista Drums con SEQ encendido y un clip vacío de `bars` compases. La duración la decide
`sinte-mcp` (fin de la última nota o de los compases, más la cola), no el largo del clip.

**Por qué**: un solo camino de render, ya probado por la spec 010 y compartido con `sinte-app` y la web;
acepta secuencias de notas (los comandos `render` de cada binario tocan una sola nota); no hace falta
mover código de `sinte-app` ni depender de él (que arrastra `sinte-audio` y `sinte-gui`).

**Diferencia aceptada**: el estudio pasa la señal por el volumen de pista y el MASTER, así que el nivel
puede no ser idéntico al de `sinte-osc render`. Se usa el volumen por defecto del estudio.

## R3. Carpeta de trabajo con la forma del directorio de presets

**Decisión**: la carpeta de trabajo tiene la misma forma que el directorio de presets (`drums/`,
`sampler/`, `projects/`) más `wav/` para los renders y `samples/` para los WAV del usuario. Por defecto
es el directorio de presets de Sinte: lo que guarda Claude aparece directamente en los programas.

**Seguridad**: las herramientas reciben nombres, no rutas de escritura. La ruta final es
`<carpeta>/<subcarpeta>/<nombre validado>.<ext>`; además se comprueba que la carpeta padre real
(siguiendo enlaces) quede dentro de la carpeta de trabajo real. Escritura con `create_new` (atómica)
salvo `overwrite: true`. Los samples del usuario se leen con una ruta relativa sin `..` cuya ruta
real quede dentro de la carpeta de trabajo.

## R4. Versiones del protocolo

**Decisión**: aceptar `2025-11-25`, `2025-06-18`, `2025-03-26` y `2024-11-05`. En todas, un servidor que
solo ofrece herramientas responde igual: `capabilities.tools`, `serverInfo`, `instructions`,
`tools/list` sin paginación y resultados con `content` de texto e `isError`. Los lotes JSON-RPC (solo en
`2025-03-26`) se rechazan con «Invalid Request»: los clientes actuales no los mandan.
