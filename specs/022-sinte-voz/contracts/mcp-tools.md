# Contract: herramientas MCP nuevas (`sinte-mcp`)

Se suman a [020/contracts/mcp-tools.md](../../020-mcp-server/contracts/mcp-tools.md) con los mismos
tipos comunes (`Name`, `SoundRef`, `Params`, `Note`, `Render`, `overwrite`) y las mismas reglas de
`Workspace`. Al implementarlas, se copian a ese contrato y a `TOOLS` (`tools/mod.rs`), como pide
`CLAUDE.md`.

Rutas nuevas:

| Qué | Ruta |
|-----|------|
| Preset de Sinte Voz | `<carpeta>/voz/<name>.json` |
| Partitura | `<carpeta>/voz/scores/<name>.json` |

`list_files` gana `"voz": {"user": […], "factory": […], "scores": […]}`. `list_parameters` acepta
`program: "voz"`. `studio_save_project` acepta pistas `"kind": "voz"` y `"lyric"` en sus clips.

## `voz_save_preset`

Argumentos: `name: Name`, `base?: SoundRef` (por defecto `Init`), `params?: Params`, `overwrite?`.
Escribe un `sinte-voz-preset`. Resultado: `{path, warnings}`.

## `voz_save_score`

Argumentos: `name: Name`, `lyric: string`, `notes: [Note]` (1–2048), `tempo?: number` (40–300,
defecto 120), `sound?: SoundRef` (defecto `Init`), `dialect?: "neutro" | "rioplatense"`,
`overwrite?`.

Valida la letra antes de escribir. Resultado:
`{path, warnings, syllables: [{note_index, text, phonemes}]}`. Con `syllables`, el asistente ve cómo
se repartió la letra sin renderizar.

## `voz_render`

Argumentos: `score: Name` (una partitura de `voz/scores/`) **o** los mismos campos que
`voz_save_score` sin `name` (partitura en línea), más los de `Render`.

Renderiza con `sinte_preset::studio::render` (la partitura como proyecto de una pista VOZ). Resultado:
`{path, seconds, warnings}`.

## Errores

Los de la spec 020, más los mensajes de `LyricError` y los de la partitura del
[data-model](../data-model.md), siempre en español y sin rutas internas.
