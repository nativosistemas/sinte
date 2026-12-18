# Contract: eventos de log (nuevos)

| Evento | Nivel | Campos | Quién |
|--------|-------|--------|-------|
| `bank_loaded` | INFO | `name`, `scheme`, `pitches`, `fragments`, `skipped`, `warnings`, `bytes`, `elapsed_ms`, `origin` (`gui` \| `cli` \| `score` \| `project` \| `mcp` \| `web`) | `sinte-preset` |
| `bank_rejected` | WARN | `reason` (`not_found` \| `no_oto` \| `too_large` \| `empty` \| `zip`), `origin` | `sinte-preset` |
| `bank_swapped` | DEBUG | `name` | quien envía el banco al motor |
| `oto_generated` | INFO | `files`, `aliases`, `unplaced`, `elapsed_ms` | `sinte-app` |

Sin rutas absolutas ni contenido de la letra. El motor de audio no registra logs; los fragmentos que falten
al cantar se cuentan en el `BankReport` al cargar, no en el audio.
