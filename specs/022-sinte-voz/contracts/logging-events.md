# Contract: Eventos de log de `sinte-voz`

Reutiliza todos los eventos de [001/contracts/logging-events.md](../../001-single-oscillator-synth/contracts/logging-events.md)
con los mismos nombres y campos. `app_started.version` lleva la versión del workspace y `command`, el
comando de `sinte-voz`. Ningún evento sale del hilo de audio. La letra completa nunca se registra
por encima de `DEBUG` (puede ser texto privado del usuario): los eventos llevan solo cuentas.

| `event` | Nivel | Campos | Emisor |
|---------|-------|--------|--------|
| `lyric_analyzed` | DEBUG | `chars`, `syllables`, `warnings`, `elapsed_us`, `origin` (`gui` \| `score` \| `cli` \| `mcp`) | quien analiza (`sinte_preset::singer::analyze_logged`) |
| `lyric_rejected` | WARN | `reason` (`LyricError::kind`: `empty`, `too_long`, `control_char`, `too_many_syllables`, `syllable_too_long`, `bad_join`, `bad_cut`), `origin` | quien analiza |
| `lyric_sheet_sent` | DEBUG | `syllables` | gui |
| `lyric_unsung` | INFO | `count`, `origin` (sílabas sin nota) | quien reparte |
| `render_started` | INFO | `score`, `preset`, `notes`, `syllables`, `sample_rate`, `output` | render |
| `render_finished` | INFO | `frames`, `elapsed_ms`, `output` | render |
| `preset_loaded`, `preset_saved`, `preset_error`, `preset_list_failed` | — | los mismos campos que en Sinte (`PresetBar<SingerFormat>`) | gui |

Una nota que no cabe en la agenda de la voz suma al contador `dropped_events` y el monitor la
informa con el evento común `note_events_dropped` (no hay un evento propio de la voz).
El estudio compila la letra de sus clips en `sinte-core`, que no registra logs: ahí no hay
`lyric_analyzed` (el valor `project` de `LyricOrigin` queda reservado).

`engine_metrics` usa `active_voices` = 1 si la voz suena y 0 si no.
