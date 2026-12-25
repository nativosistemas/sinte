# Contract: mapas de alias

Cómo se traduce cada contexto de sílaba del español (fonemas de la spec 022, ya realizados por dialecto) a
un alias del banco. Para cada contexto se prueban los candidatos en orden y se guarda el primero que existe
en la tabla de unidades (R3). `V` = vocal, `P` = vocal previa, `C` = consonante, `CC` = grupo.

## Símbolos por fonema

| Fonema (spec 022) | `es-vccv` | `ja-vcv` (romaji) | Sustituto si falta |
|-------------------|-----------|-------------------|--------------------|
| /p t k/ | `p t k` | `p t k` | — |
| /b d g/ (oclusivas) | `b d g` | `b d g` | — |
| /β ð ɣ/ | `B D G` | `b d g` | `b d g` |
| /f/ | `f` | `f` (`fa` = ふぁ) | `h` |
| /s/ | `s` | `s` (`si` de `sp/`) | — |
| /x/ | `x` | `h` | `h` |
| /tʃ/ | `ch` | `ch` | — |
| /ʃ/ | `sh` | `sh` | `ch` |
| /ʒ/ (rioplatense) | `jj` | `ll`/`y` | `y` |
| /ʝ/ (neutro) | `y` | `y` | — |
| /m n/ | `m n` | `m n` | — |
| /ɲ/ | `nJ` | `ny` (`nia` de `sp/`) | `n` + `i` |
| /ŋ/ | `n` | `n` | `n` |
| /l/ | `l` | `l` en coda; ataque → `r` | `r` |
| /ɾ/ | `r` | `r` | — |
| /r/ (múltiple) | `rr` | `rr` (`sp/`) | `r` |
| /j w/ (semivocales) | `I U` | `y w` | `i u` |

## Candidatos por contexto

### Ataque

| Mapa | Orden |
|------|-------|
| `es-vccv` | `-CCV`, `CCV`, `-CV`, `CV`, `_CV` (tras un grupo partido) |
| `ja-vcv` | `P CV`, `- CV`, `CV2` (extras de `sp/`, como `tra2`), `CV`, kana de `CV` |
| `cv` | `- CV`, `CV`, kana de `CV` |

Un grupo sin fragmento propio se parte: primera consonante como coda de la vocal previa (`P C`) o como
ataque aislado (`-C`), y el resto como ataque.

### Coda, final y vocal

| Mapa | Coda | Final | Vocal tras vocal |
|------|------|-------|------------------|
| `es-vccv` | `V CC`, `V C`, `VC` | `V-`, `V R` | `P V`, `PV` |
| `ja-vcv` | `V C` | `V R`, `V -` | `P V` |
| `cv` | — | — | `V` |

## Kana (respaldo de `ja-vcv` y `cv`)

Tabla romaji → kana de la sílaba (hiragana; si no existe, katakana): `ka→か`, `sa→さ`, `shi→し`, `chi→ち`,
`tsu→つ`, `fa→ふぁ`, `ja→じゃ`, `nya→にゃ`, `la`→`ら` (sustituto) …, completa en
`sinte-core/src/singer/bank/kana.rs`.

## Detección automática del mapa

1. Si el preset o la partitura fija `scheme`, se usa ese.
2. Si hay alias que empiezan con `-` seguido de letra (`-ka`) y codas sin espacio (`ak`) → `es-vccv`.
3. Si hay alias con espacio vocal–sílaba (`a ka`) → `ja-vcv`.
4. Si no → `cv`.
