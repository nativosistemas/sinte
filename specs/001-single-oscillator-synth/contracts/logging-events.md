# Contract: Eventos de log y métricas

Los nombres de evento (campo `event`) y sus campos son estables: dashboards y tests dependen de ellos.
Todos se emiten en stderr. Ningún evento se emite desde el hilo de audio.

| `event` | Nivel | Campos | Emisor |
|---------|-------|--------|--------|
| `app_started` | INFO | `version`, `command` | app |
| `audio_stream_started` | INFO | `device`, `sample_rate`, `channels`, `sample_format`, `buffer_size` | audio |
| `audio_unavailable` | ERROR | `reason` | app |
| `audio_stream_error` | ERROR | `error` | monitor (lee contador) / callback de error |
| `midi_connected` | INFO | `port` | audio::midi |
| `midi_unavailable` | WARN | `reason` | app |
| `engine_metrics` | INFO | `callbacks`, `frames`, `stream_errors`, `dropped_events`, `active_voices` (spec 003), `peak_load_pct` | monitor |
| `dsp_overload` | WARN | `peak_load_pct`, `threshold_pct` (80) | monitor |
| `render_started` | INFO | `note`, `seconds`, `sample_rate`, `waveform`, `output` | render |
| `render_finished` | INFO | `frames`, `elapsed_ms`, `output` | render |
| `app_panic` | ERROR | `message`, `location` | panic hook |
| `app_stopped` | INFO | — | app |
| `preset_dir` | INFO | `dir` (spec 005) | app |
| `preset_dir_unavailable` | WARN | — (spec 005) | app |
| `preset_loaded` | INFO | `name`, `warnings` (spec 005) | gui |
| `preset_saved` | INFO | `name`, `replaced` (spec 005) | gui |
| `preset_error` | WARN | `error` (spec 005) | gui |
| `preset_list_failed` | WARN | `error` (spec 005) | gui |

Formato JSON: una línea por evento (`tracing-subscriber` json), con `timestamp`, `level`, `target`,
`fields.event` y el resto de campos dentro de `fields`.
