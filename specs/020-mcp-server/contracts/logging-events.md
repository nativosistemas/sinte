# Contract: eventos de log de `sinte-mcp`

Van a la salida de error (la salida estándar es del protocolo). Los nombres de archivo van sin la
carpeta en `INFO`; la ruta completa solo en `DEBUG`.

| `event` | Nivel | Campos |
|---------|-------|--------|
| `app_started` | INFO | `version`, `command` (`"mcp"`) |
| `app_failed` | ERROR | `error` (no se pudo abrir la carpeta de trabajo; sale con 2) |
| `mcp_ready` | DEBUG | `dir` (carpeta de trabajo) |
| `mcp_initialized` | INFO | `protocol_version`, `client` (nombre que da el cliente) |
| `mcp_tool_called` | INFO | `tool`, `ok`, `elapsed_ms` |
| `mcp_file_written` | INFO | `kind` (`osc` \| `drums` \| `sampler` \| `studio` \| `wav`), `name` |
| `mcp_bad_message` | WARN | `reason` (`parse` \| `too_long` \| `invalid_request`) |
| `mcp_stopped` | INFO | `reason` (`eof` \| `io_error`) |
| `studio_sample_silenced` | WARN | `track` (lo emite `sinte_preset::studio::render`) |
