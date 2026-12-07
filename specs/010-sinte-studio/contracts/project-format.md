# Contrato: formato `sinte-studio-project` v1

```json
{
  "format": "sinte-studio-project", "version": 1, "name": "Demo",
  "tempo": 120.0, "metronome": false, "master_volume": 0.8,
  "tracks": [
    { "kind": "drums", "volume": 1.0, "pan": 0.0, "mute": false, "solo": false,
      "seq": false, "sound": { "format": "sinte-drums-kit", "version": 1, "...": "..." } },
    { "kind": "sinte", "volume": 0.9, "pan": -0.2, "mute": false, "solo": false,
      "sound": { "format": "sinte-preset", "version": 1, "...": "..." } }
  ],
  "clips": [ { "track": 0, "start": 0, "length": 3840, "notes": [[0, 240, 36, 100], [960, 240, 38, 90]] } ]
}
```

Reglas de lectura: tamaño ≤ 4 MiB; `format` exacto; `version` ≤ 1; ≤ 8 pistas; `kind` ∈ {sinte, drums};
`sound` válido para su tipo (mismas reglas que los presets); números no finitos ⇒ rechazo; mezcla y tempo
saturados al rango; `track` < número de pistas; `start`, `length` (múltiplo de 3840, ≥ 3840) y notas dentro de
los límites de [data-model](../data-model.md); `note` 0–127; `velocity` 1–127; ≤ 256 clips; ≤ 65 536 notas.
Claves desconocidas se ignoran. Cualquier violación ⇒ `PresetError` y nada cambia.
