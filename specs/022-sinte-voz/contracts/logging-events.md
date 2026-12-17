# Contract: Eventos de log de `sinte-voz`

Reutiliza todos los eventos de [001/contracts/logging-events.md](../../001-single-oscillator-synth/contracts/logging-events.md)
con los mismos nombres y campos. `app_started.version` lleva la versión del workspace y `command`, el
comando de `sinte-voz`. Ningún evento sale del hilo de audio. La letra completa nunca se registra
por encima de `DEBUG` (puede ser texto privado del usuario): los eventos llevan solo cuentas.

| `event` | Nivel | Campos | Emisor |
|---------|-------|--------|--------|
| `lyric_analyzed` | DEBUG | `chars`, `syllables`, `warnings`, `elapsed_us`, `origin` (`gui` \| `score` \| `project` \| `cli` \| `mcp`) | quien analiza |
| `lyric_rejected` | WARN | `reason` (variante de `LyricError`), `origin` | quien analiza |
| `lyric_sheet_sent` | DEBUG | `syllables` | gui |
| `lyric_unsung` | INFO | `count`, `origin` (sílabas sin nota) | quien reparte |
| `singer_schedule_overflow` | WARN | `dropped` (diferencia del contador `dropped_events`, leída por el monitor) | monitor |
| `render_started` | INFO | `score`, `preset`, `notes`, `syllables`, `sample_rate`, `output` | render |
| `render_finished` | INFO | `frames`, `elapsed_ms`, `output` | render |
| `preset_loaded`, `preset_saved`, `preset_error`, `preset_list_failed` | — | los mismos campos que en Sinte (`PresetBar<SingerFormat>`) | gui |

`engine_metrics` usa `active_voices` = 1 si la voz suena y 0 si no.
