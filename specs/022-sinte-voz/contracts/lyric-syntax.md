# Contract: Sintaxis de la letra, silabeo y G2P

Este contrato fija qué escribe el usuario y qué canta Sinte Voz. La implementación vive en
`sinte_core::singer::{lyric, syllable, g2p}`. Las pruebas son la tabla de SC-2203
(`crates/sinte-core/tests/fixtures/silabeo.tsv`, ≥ 200 palabras) y los casos de este documento.

## Signos

| Signo | Dónde | Efecto | Ejemplo |
|-------|-------|--------|---------|
| espacio, salto de línea | entre palabras | separa palabras | `canta y no llores` |
| `-` | solo, entre espacios | melisma: la nota alarga la vocal anterior | `a - - mor` = «a» en 3 notas, «mor» en 1 |
| `_` | entre dos palabras o sílabas | sinalefa: las dos sílabas van en una nota | `la_a-mo`, `que_es-te` |
| `/` | dentro de una palabra | corte manual: reemplaza el silabeo automático de esa palabra | `ma/ri/po/sa`, `gu/i/on` |
| `-` dentro de una palabra | entre letras | igual que `/` (guion de silabeo) | `can-ción` |
| `, . ; : ¿ ? ¡ ! « » " ' ( )` | cualquiera | se ignoran sin aviso | — |

Un `-` pegado a una palabra (`ca-sa`) separa sílabas; un `-` suelto es melisma. Un melisma al
principio de la letra no tiene vocal anterior: se canta VOWEL.

## Silabeo

Las reglas se aplican en orden a cada palabra, después de la normalización (R6):

1. **Núcleos**: se agrupan las vocales seguidas. Forman diptongo o triptongo si al menos una de ellas
   es *i/u* átona (*ai, ei, oi, au, eu, ou, ia, ie, io, ua, ue, uo, iu, ui*). Forman hiato si son dos
   abiertas (*a, e, o*) o si la *i/u* lleva tilde (*í, ú*). La *h* entre vocales no impide el
   diptongo (*prohi-bir* → *prohi*). La *y* final de palabra tras vocal es semivocal (*rey*, *muy*).
2. **Dígrafos** indivisibles: *ch, ll, rr, qu, gu* (antes de *e, i*).
3. **Una consonante** entre vocales va con la vocal siguiente: *ca-sa*.
4. **Dos consonantes**: si forman grupo inseparable (*pr, br, tr, dr, cr, gr, fr, pl, bl, cl, gl, fl*),
   van con la vocal siguiente (*o-tro*). Si no, se reparten (*can-to*). *tl* se separa (*at-las*).
5. **Tres o cuatro consonantes**: las dos últimas van con la vocal siguiente si forman grupo
   inseparable (*hom-bre*, *ins-tru-men-to*). Si no, solo la última (*cons-tan-te*).

| Palabra | Sílabas |
|---------|---------|
| canción | can · ción |
| país | pa · ís |
| paisaje | pai · sa · je |
| cielo | cie · lo |
| guerra | gue · rra |
| pingüino | pin · güi · no |
| instrumento | ins · tru · men · to |
| construir | cons · truir |
| leer | le · er |
| ahí | a · hí |
| buey | buey |
| atlas | at · las |

## G2P

La tabla del [data-model](../data-model.md#fonemas)
fija las reglas por grafía. Además:

- **Contexto de frase**: el contexto de una oclusiva sonora (inicio de frase o tras nasal) sigue
  entre palabras dentro de una frase. Un signo de puntuación (`, . ; : ? !`) o un salto de línea
  reinicia la frase.
- **Sinalefa**: las dos vocales unidas por `_` forman un solo núcleo. La primera pasa a semivocal si
  es *i/u*; si no, ambas se cantan con una transición `TRANSITION_VV_MS`.
- **Excepciones de la *x*** (lista cerrada): `méxico`, `mexicano`, `mexicana`, `oaxaca`, `texas`,
  `xavier` → `X`.

| Entrada | Fonemas (NEUTRO) | Fonemas (RIOPLATENSE) |
|---------|------------------|----------------------|
| `la` | l a | l a |
| `queso` | k e s o | k e s o |
| `guerra` | g e r a | g e r a |
| `pingüino` | p i ŋ g w i n o | p i ŋ g w i n o |
| `cielo` | s j e l o | s j e l o |
| `lluvia` | ʝ u β j a | ʃ u β j a |
| `yo` | ʝ o | ʃ o |
| `rey` | r e j | r e j |
| `ahora` | a o ɾ a | a o ɾ a |
| `mucho` | m u tʃ o | m u tʃ o |
| `un gato` | u ŋ g a t o | u ŋ g a t o |
| `el gato` | e l ɣ a t o | e l ɣ a t o |
| `taxi` | t a k s i | t a k s i |
| `méxico` | m e x i k o | m e x i k o |
| `cantar` | k a n t a ɾ | k a n t a ɾ |
| `honra` | o n r a | o n r a |

La salida de `sinte-voz phonemes` usa exactamente estos símbolos IPA, con `·` entre sílabas y la
nota que canta cada una cuando se pasa una partitura (ver [cli.md](cli.md)).
