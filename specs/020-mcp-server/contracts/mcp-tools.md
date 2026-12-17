# Contract: herramientas MCP de `sinte-mcp`

Todas las herramientas reciben un objeto JSON y responden con un resultado MCP cuyo `content` es un
único texto con un objeto JSON (`to_string_pretty`). Un error de la herramienta vuelve como resultado
con `isError: true` y un texto en español; no corta la sesión.

## Tipos comunes

| Tipo | Forma | Reglas |
|------|-------|--------|
| `Name` | texto | `sinte_preset::validate_name`: 1–48 caracteres; letras, dígitos, espacio y `- _ ( ) .`; no empieza ni termina por punto; no es un dispositivo reservado de Windows. |
| `SoundRef` | texto | Nombre de un preset: primero el de la carpeta de trabajo, si no el de fábrica. |
| `Params` | objeto `clave → número \| texto` | Claves de `list_parameters`. Un texto solo vale para parámetros con opciones (su etiqueta, sin distinguir mayúsculas). Clave desconocida, valor no finito o etiqueta inexistente: error. Fuera de rango: se satura y se avisa en `warnings`. |
| `Note` | `{note, start, length, velocity?}` | `note` entero 0–127 (60 = C4); `start` ≥ 0 y `length` > 0 en negras (pulsos); `velocity` entero 1–127, por defecto 100. Se pasa a ticks (960 por negra) redondeando; una duración nunca baja de 1 tick. |
| `Render` | `output?`, `sample_rate?`, `tail_seconds?`, `overwrite?` | `output`: `Name` del WAV (por defecto, el del sonido o proyecto); `sample_rate` 44100, 48000 (defecto), 88200 o 96000; `tail_seconds` 0–10, por defecto 2. |
| `overwrite` | booleano, defecto `false` | Sin él, si el archivo ya existe la herramienta falla sin tocarlo. |

Los archivos se escriben en:

| Qué | Ruta |
|-----|------|
| Preset de Sinte Osc | `<carpeta>/<name>.json` |
| Kit de Sinte Drums | `<carpeta>/drums/<name>.json` |
| Preset de Sinte Sampler | `<carpeta>/sampler/<name>.json` |
| Proyecto de Sinte Studio | `<carpeta>/projects/<name>.json` |
| WAV | `<carpeta>/wav/<output>.wav` |

Las subcarpetas se crean si faltan. El resultado de una escritura es
`{ "path": "<ruta absoluta>", "warnings": [ … ], … }`.

## Herramientas

### `list_files`

Argumentos: ninguno. Resultado: `{ "dir", "osc": {"user": […], "factory": […]}, "drums": {…},
"sampler": {…}, "voz": {"user": […], "factory": […], "scores": […]}, "studio": {"user": […]},
"samples": […], "wav": […] }`. `samples` son los `.wav` de
`<carpeta>/samples/` (rutas relativas a la carpeta); `wav` son los renders de `<carpeta>/wav/`. Cada lista
tiene como mucho 1000 entradas.

### `list_parameters`

Argumentos: `program`: `"osc" | "drums" | "sampler" | "voz"`. Resultado: `{ "program", "params": [ { "key",
"name", "min", "max", "default", "kind" ("continuous" | "stepped" | "toggle" | "choice"), "unit",
"options"? } ] }`. Para `drums` también `tracks`: las claves de las filas de un patrón.

### `osc_save_preset`

`{ name: Name, base?: SoundRef, params?: Params, overwrite? }`. Parte de `base` (o de los valores por
defecto), aplica `params` y guarda.

### `osc_render`

`{ preset: SoundRef, notes: [Note] (1–4096), tempo?: BPM (defecto 120), …Render }`. Toca las notas con el
preset y escribe el WAV. Dura hasta el final de la última nota más la cola; como mucho 60 s.

### `drums_save_kit`

`{ name: Name, base?: SoundRef, params?: Params, patterns?: [ { number: 1–16, rows: { kick?, snare?,
clap?, closed_hat?, open_hat?, low_tom?, high_tom?, rim? } } ], overwrite? }`. Cada fila son 16
caracteres: `.` apagado, `x` golpe, `X` acento. Un patrón listado reemplaza al de `base` entero (las filas
que faltan quedan apagadas); los patrones no listados quedan como en `base`.

### `drums_render`

`{ kit: SoundRef, pattern?: 1–16 (defecto: el del kit), bars?: 1–64 (defecto 4), tempo?: BPM (defecto:
el del kit), …Render }`. El secuenciador toca el patrón esos compases, con el swing del kit; como mucho
60 s.

### `sampler_save_preset`

`{ name: Name, base?: SoundRef, sample?: { "factory": "sine" | "pluck" | "pad" | "bass" } | { "file":
ruta relativa a la carpeta }, params?: Params, overwrite? }`. El archivo se valida (formato WAV y límites
del sampler) antes de guardar. El preset guarda la ruta absoluta del archivo, como el sampler.

### `sampler_render`

`{ preset: SoundRef, notes: [Note] (1–4096), tempo?, …Render }`. Como `osc_render`.

### `voz_save_preset` (spec 022)

`{ name: Name, base?: SoundRef, params?: Params, overwrite? }`. Como `osc_save_preset`, para Sinte Voz:
escribe un `sinte-voz-preset` en `<carpeta>/voz/<name>.json`. `base` por defecto: `Init`. Las opciones
se dan por clave (`vowel`: `a e i o u`; `dialect`: `neutro rioplatense`).

### `voz_save_score` (spec 022)

`{ name: Name, lyric: string (1–4096 caracteres), notes: [Note] (1–2048), tempo?, sound?: SoundRef,
dialect?: "neutro" | "rioplatense", overwrite? }`. Valida la letra y escribe una partitura
`sinte-voz-score` en `<carpeta>/voz/scores/<name>.json`. Resultado: `{ path, warnings, syllables:
[{ note_index, text, phonemes }] }`: cómo se repartió la letra sobre las notas, sin renderizar. Una
letra inválida es un error con el mensaje de la letra (por ejemplo «El «_» de la posición 4 tiene que
estar entre dos vocales.») y no escribe nada.

### `voz_render` (spec 022)

`{ score: Name }` (una partitura de `voz/scores/`) **o** `{ lyric, notes, tempo?, sound?, dialect? }`
(en línea), no ambos, más `…Render`. Canta la partitura con el motor del estudio (una pista VOZ) y
escribe el WAV en `<carpeta>/wav/`. Como `osc_render`.

### `studio_save_project`

```json
{ "name": "Mi tema", "tempo": 124, "master_volume": 0.8,
  "tracks": [ { "kind": "drums", "sound": "House", "seq": true },
              { "kind": "osc", "sound": "Acid Line", "volume": 0.7, "pan": -0.2 } ],
  "clips":  [ { "track": 1, "start_bar": 1, "bars": 8 },
              { "track": 2, "start_bar": 1, "bars": 8,
                "notes": [ { "note": 36, "start": 0, "length": 0.5 } ] } ],
  "overwrite": false }
```

- `tracks`: 1–8; `kind` `"osc" | "drums" | "sampler" | "voz"`; `sound` es un `SoundRef` de ese programa;
  `volume` 0–2 (defecto el del estudio), `pan` −1–1, `mute`, `solo`; `seq` (solo `drums`, defecto
  `true`): el secuenciador del kit sigue al transporte del estudio y toca toda la canción.
- `clips`: 0–256; `track` 1-based; `start_bar` ≥ 1; `bars` ≥ 1; `notes` relativas al inicio del clip
  (deben caber en el clip). En una pista `drums` las notas disparan los golpes por el mapa General MIDI
  (36 bombo, 38 caja, 39 palmada, 42 charles cerrado, 46 abierto, 45 tom grave, 50 tom agudo, 37 aro).
- En una pista `voz`, un clip puede llevar `"lyric"`: la letra que canta sobre sus notas (spec 022).
  Una letra en un clip de otra pista es un error.
- Los límites son los del formato de proyecto (512 compases, 65 536 notas).

### `studio_export`

`{ project: Name, …Render }`. Renderiza el proyecto guardado en `<carpeta>/projects/` como el botón
EXPORT del estudio: sin metrónomo, desde el compás 1 hasta el final del último clip, más la cola. Como
mucho 300 s.
