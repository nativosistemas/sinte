# Contract: línea de comandos de `sinte-mcp`

```text
sinte-mcp [--dir <CARPETA>] [--log-format pretty|json]
```

| Opción | Defecto | Efecto |
|--------|---------|--------|
| `--dir` | el directorio de presets de Sinte (`SINTE_PRESET_DIR` o `~/.config/sinte/presets`, `%APPDATA%\sinte\presets`, `~/Library/Application Support/sinte/presets`) | Carpeta de trabajo. Debe existir; el servidor no la crea. |
| `--log-format` | `pretty` | Formato de los logs en la salida de error. El nivel sale de `RUST_LOG` (defecto `info`). |

- Entrada estándar: mensajes JSON-RPC, uno por línea. Fin de la entrada: el servidor termina con 0.
- Salida estándar: solo respuestas JSON-RPC, una por línea.
- Salida de error: logs.

| Código | Cuándo |
|--------|--------|
| 0 | La entrada estándar se cerró. |
| 1 | Error de E/S en la entrada o la salida estándar. |
| 2 | Argumentos inválidos, carpeta inexistente o sin directorio de presets que usar por defecto. |
