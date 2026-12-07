# Contrato: eventos de log de Sinte Studio

| Evento | Nivel | Campos |
|--------|-------|--------|
| `app_started` / `app_stopped` | INFO | `version`, `command` |
| `studio_project_loaded` | INFO | `name`, `tracks`, `clips` |
| `studio_project_saved` | INFO | `name`, `path` |
| `studio_project_rejected` | WARN | `reason` |
| `studio_track_added` / `studio_track_removed` | INFO | `slot`, `kind` |
| `studio_take_recorded` | INFO | `track`, `notes`, `bars` |
| `studio_take_truncated` | WARN | `limit` |
| `studio_export_started` / `studio_export_finished` | INFO | `output`, `frames`, `elapsed_ms` |
| `studio_export_failed` | ERROR | `reason` |
| `studio_song_dropped` | DEBUG | — (cola de canciones llena; se reenvía en el siguiente frame) |

Además, los de audio, MIDI y métricas ya definidos (specs 001–009). El hilo de audio no registra logs.
