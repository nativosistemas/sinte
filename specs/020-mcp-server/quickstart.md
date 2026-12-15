# Quickstart: Servidor MCP de Sinte (020)

## Compilar

```bash
cargo build --release -p sinte-mcp      # target/release/sinte-mcp
```

## Probar a mano

```bash
mkdir -p /tmp/sinte-mcp
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"prueba","version":"0"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"osc_render","arguments":{"preset":"Acid Line","notes":[{"note":45,"start":0,"length":0.5}]}}}' \
  | target/release/sinte-mcp --dir /tmp/sinte-mcp
ls /tmp/sinte-mcp/wav     # Acid Line.wav
```

## Claude Code

```bash
claude mcp add sinte -- /ruta/a/sinte-mcp --dir /ruta/a/mi-carpeta
```

## Claude Desktop

En `claude_desktop_config.json` (Configuración → Desarrollador → Editar configuración):

```json
{ "mcpServers": { "sinte": { "command": "/ruta/a/sinte-mcp", "args": ["--dir", "/ruta/a/mi-carpeta"] } } }
```

Sin `--dir`, el servidor usa el directorio de presets de Sinte y lo que guarda aparece en los
programas. Con `--dir`, para verlo en los programas, ábrelos con `SINTE_PRESET_DIR=/ruta/a/mi-carpeta`.

## Comprobaciones manuales pendientes

1. Claude Desktop: «armame un beat de house a 124 y exportalo» deja un kit en `drums/` y un WAV en `wav/`.
2. Claude Code: lo mismo con un preset de Osc y un proyecto de Studio de dos pistas.
3. Abrir en Sinte Osc, Drums, Sampler y Studio lo que guardó el servidor.
