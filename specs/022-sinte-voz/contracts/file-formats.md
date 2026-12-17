# Contract: Formatos de archivo

Todos son JSON UTF-8 legible, con `format` y `version`, de 64 KiB como mucho y validados como
entrada no confiable (Principio III): una clave desconocida en la raíz se ignora; un valor no finito
o de tipo incorrecto es un error; un valor fuera de rango se satura y se avisa (igual que los presets
de Sinte).

## Preset de voz: `sinte-voz-preset` v1

Ruta: `<presets>/voz/<nombre>.json`.

```json
{
  "format": "sinte-voz-preset",
  "version": 1,
  "name": "Soprano",
  "params": {
    "tension": 0.55, "breath": 0.1, "formant": 0.18, "vowel": "a", "dialect": "rioplatense",
    "vibrato": 45, "vib_rate": 5.8, "vib_delay": 300, "portamento": 60, "vel_sens": 0.5,
    "attack": 10, "decay": 300, "sustain": 1, "release": 120,
    "chorus_mode": 0, "delay_time": 350, "delay_feedback": 0.3, "delay_mix": 0,
    "reverb_size": 0.6, "reverb_damp": 0.4, "reverb_mix": 0.25,
    "volume": 0.8, "pan": 0
  }
}
```

- Un parámetro que falta toma su valor por defecto (los presets de la 022 cargan en la 023 cuando
  aparezca `engine`).
- Las opciones se guardan por clave: `vowel` ∈ `a e i o u`; `dialect` ∈ `neutro rioplatense`.
  `chorus_mode` se guarda como número (0 = OFF, 1 = I, 2 = II, 3 = I+II), igual que en los presets de Sinte.
- La letra **nunca** forma parte del preset (FR-2214).

## Partitura: `sinte-voz-score` v1

Ruta libre en el CLI; `<carpeta>/voz/scores/<nombre>.json` en `sinte-mcp`.

```json
{
  "format": "sinte-voz-score",
  "version": 1,
  "name": "Cielito lindo",
  "tempo": 96,
  "sound": { "preset": "Tenor" },
  "dialect": "rioplatense",
  "lyric": "De la Sie-rra Mo-re-na, cie-li-to lin-do, vie-nen ba-jan-do",
  "notes": [
    { "note": 67, "start": 0,   "length": 0.5 },
    { "note": 72, "start": 0.5, "length": 1, "velocity": 110 }
  ]
}
```

| Campo | Regla |
|-------|-------|
| `sound` | `{"preset": "<nombre>"}` (usuario, luego fábrica) o `{"params": {…}}` con las claves del preset. Por defecto, `{"preset": "Init"}` |
| `dialect` | opcional; reemplaza el DIALECT del sonido |
| `notes` | 1–2048; misma forma y reglas que el tipo `Note` de `sinte-mcp` (negras; 960 ticks por negra); `start + length ≤` el largo máximo de una canción del Studio |
| solapes | se aceptan: la voz es monofónica y la última nota corta a la anterior (Edge Cases) |

## Proyecto del Studio: cambios en `sinte-studio-project` v1

`PROJECT_FORMAT_VERSION` no cambia (research R9).

Solo se muestran las claves nuevas; el resto del proyecto no cambia.

```json
{
  "tracks": [
    { "kind": "voz", "volume": 1, "pan": 0, "mute": false, "solo": false,
      "sound": { "…": "el mismo objeto que un sinte-voz-preset" } }
  ],
  "clips": [
    { "track": 0, "start": 0, "length": 3840,
      "notes": [ [0, 480, 67, 100], [480, 960, 72, 110] ],
      "lyric": "can-ta y no" }
  ],
  "automation": [ { "target": "voz:vibrato", "track": 0, "points": [ ] } ]
}
```

- `lyric` es opcional y solo se acepta en clips de pistas `voz`. En otra pista es un error de
  proyecto («El clip `<n>` tiene letra pero su pista no es VOZ.»).
- Una letra inválida (`LyricError`) hace que el proyecto no cargue, con el mensaje de la letra y el
  número del clip.
