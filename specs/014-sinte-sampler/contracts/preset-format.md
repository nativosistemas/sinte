# Contract: Formato `sinte-sampler-preset` v1

```json
{
  "format": "sinte-sampler-preset",
  "version": 1,
  "name": "Warm Pad",
  "params": { "root": 60, "mode": "loop", "loop_start": 0.3, "loop_end": 0.8, "crossfade": 0.2, "release": 900 },
  "sample": { "factory": "pad" }
}
```

- `params`: las claves son `SamplerParamId::key` y los valores siguen las mismas reglas que Sinte: una
  clave ausente toma su valor por defecto, una desconocida se ignora con aviso y un valor fuera de rango
  se satura. Las elecciones se escriben con su etiqueta (`"one_shot"` / `"loop"`, tipos de filtro y modos
  de chorus como en Sinte).
- `sample`: `null`, `{"path": "<ruta absoluta UTF-8, ≤ 4096 bytes>"}` o `{"factory": "sine" | "pluck" |
  "pad" | "bass"}`. Cualquier otra forma, una ruta relativa o un id de fábrica desconocido ⇒ archivo
  inválido. El preset **nunca** contiene audio (Q1).
- Se rechazan sin cambiar nada: un `format` distinto (incluidos `sinte-preset` y `sinte-drums-kit`), una
  `version` mayor que 1, JSON mal formado o un archivo de más de 64 KiB.
- La escritura es la misma que en Sinte (archivo temporal + renombrado, sin seguir symlinks) y va a
  `<dir de presets>/sampler/<nombre>.json`.
- Ida y vuelta exacta: `from_json(to_json(p)) == p` para cualquier preset válido.
- Cargar un preset cuyo sample no se puede cargar aplica los parámetros y deja el estado `Missing` o
  `Failed` (FR-1463).

## Presets de fábrica (research R10)

| Nombre | Sample | Modo | Notas |
|--------|--------|------|-------|
| `Init` | `sine` | ONE-SHOT | parámetros por defecto |
| `Pluck` | `pluck` | ONE-SHOT | release corto |
| `Warm Pad` | `pad` | LOOP | crossfade 20 %, attack y release largos, filtro paso bajo |
| `Sub Bass` | `bass` | LOOP | filtro paso bajo con envolvente |

## Estado del plugin

El preset actual tal cual (mismo JSON y mismas reglas), con un límite de 64 KiB. Un estado inválido se
rechaza sin cambiar nada.

## Pista SAMPLER del Studio

En el proyecto del Studio (spec 010), una pista con `"kind": "sampler"` lleva en `"sound"` un preset
`sinte-sampler-preset` completo. Un proyecto sin pistas SAMPLER se lee y se escribe exactamente igual que
antes (sus pruebas no cambian). Al abrir el proyecto, cada pista SAMPLER carga su sample con `load_now`
antes de que empiece el audio; las que fallan quedan en silencio con el aviso en su panel EDIT.
