# Contract: Eventos de log de `sinte-sampler`

Reutiliza todos los eventos de [001/contracts/logging-events.md](../../001-single-oscillator-synth/contracts/logging-events.md)
con los mismos nombres y campos. `app_started.version` lleva la versión del workspace y `command`, el
comando de `sinte-sampler`. Ningún evento sale del hilo de audio.

Los campos `name` llevan solo el nombre del archivo, nunca la ruta completa (Principio III). La ruta
completa solo aparece en `DEBUG`.

| `event` | Nivel | Campos | Emisor |
|---------|-------|--------|--------|
| `sample_loaded` | INFO | `id`, `name`, `frames`, `channels`, `sample_rate`, `elapsed_ms`, `origin` (`gui` \| `preset` \| `state` \| `project` \| `cli`) | sample-loader |
| `sample_rejected` | WARN | `name`, `reason` (variante de `SampleError`), `origin` | sample-loader |
| `sample_missing` | WARN | `name`, `origin` | sample-loader |
| `sample_unloaded` | INFO | `id` | sample-loader |
| `sample_dialog_failed` | WARN | `reason` | gui |
| `sample_swap_pending` | DEBUG | `queued` (swaps a la espera porque el motor aún funde el anterior) | sample-loader |
| `studio_sample_silenced` | WARN | `track` (la pista SAMPLER cuyo sample no se pudo cargar queda en silencio en el render) | studio-render |
| `render_started` | INFO | `preset`, `sample`, `note`, `velocity`, `seconds`, `sample_rate`, `output` | render |
| `render_finished` | INFO | `frames`, `elapsed_ms`, `output` | render |
| `preset_loaded`, `preset_saved`, `preset_error`, `preset_list_failed` | — | los mismos campos que en Sinte (`PresetBar<SamplerFormat>`) | gui |

`engine_metrics` usa `active_voices` = voces sonando (0–8).
