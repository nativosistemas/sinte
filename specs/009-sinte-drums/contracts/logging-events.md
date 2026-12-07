# Contract: Eventos de log de `sinte-drums`

Reutiliza todos los eventos de [001/contracts/logging-events.md](../../001-single-oscillator-synth/contracts/logging-events.md)
con los mismos nombres y campos. `app_started.version` lleva la versión del workspace y `command`, el
comando de `sinte-drums`. Ningún evento sale del hilo de audio.

Eventos nuevos o con campos distintos:

| `event` | Nivel | Campos | Emisor |
|---------|-------|--------|--------|
| `render_started` | INFO | `kit`, `pattern`, `bars`, `tempo`, `swing`, `seconds`, `sample_rate`, `output` | render |
| `render_finished` | INFO | `frames`, `elapsed_ms`, `output` | render |
| `preset_loaded`, `preset_saved`, `preset_error`, `preset_list_failed` | — | los mismos campos que en Sinte; la barra de kits es la misma barra de presets (`PresetBar<DrumKitFormat>`) | gui |
| `gui_hit_dropped` | DEBUG | `track` | gui (cola llena) |

`engine_metrics` usa `active_voices` = número de pistas sonando (0–8).
