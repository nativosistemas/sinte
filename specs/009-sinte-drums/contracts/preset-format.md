# Contract: Formato de kit `sinte-drums-kit` v1

```json
{
  "format": "sinte-drums-kit",
  "version": 1,
  "name": "808 Basic",
  "params": { "tempo": 120, "swing": 0.5, "kick_tune": 50, "kick_decay": 400 },
  "patterns": [
    ["x...x...x...x...", "....x.......x...", "................", "x.x.x.x.x.x.x.x.",
     "................", "................", "................", "................"]
  ]
}
```

- `params`: las claves son `DrumParamId::key`; `seq` no se escribe y, si aparece, se ignora con aviso.
  Una clave ausente toma su valor por defecto y una desconocida se ignora con aviso (igual que en Sinte).
  Los valores fuera de rango se saturan.
- `patterns`: de 0 a 16 patrones; cada uno es exactamente 8 filas, en el orden de `Track::ALL`, de
  exactamente 16 caracteres: `.` apagado, `x` normal, `X` acento. Los patrones que faltan quedan vacíos.
  Cualquier otro carácter, longitud o número de filas ⇒ archivo inválido.
- Se rechazan sin cambiar nada: un `format` distinto (incluido `sinte-preset`), una `version` mayor que 1,
  JSON mal formado o un archivo de más de 64 KiB.
- La escritura es la misma que en Sinte (archivo temporal + renombrado, sin seguir symlinks) y va a
  `<dir de presets>/drums/<nombre>.json`.
- Ida y vuelta exacta: `from_json(to_json(kit)) == kit` para cualquier kit válido (SC-905).

## Estado del plugin

`{"kit": <kit como arriba>, "seq": 0|1}`, con el mismo límite de 64 KiB. Un estado inválido se rechaza
sin cambiar nada.
