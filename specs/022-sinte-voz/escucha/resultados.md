# Prueba de escucha de Sinte Voz (SC-2204)

Una sola persona, el autor del proyecto, escucha y anota lo que oye **sin mirar** `vocales.json`
ni `palabras.json` (ahí está la respuesta). Ver `quickstart.md`, paso 8.

## Cómo generar los audios

```bash
make voz-escucha        # deja vocales.wav, palabras.wav y cielito.wav en target/escucha
```

- `vocales.wav`: 5 vocales sueltas, una cada 2 s, en orden aleatorio fijo.
- `palabras.wav`: 30 palabras, todas en la misma nota (La 3), con un silencio entre cada una.
- `cielito.wav`: una frase cantada, solo para escuchar el resultado en música (no se puntúa).

Preset Init, dialecto rioplatense, 48 kHz.

## Datos

- Fecha:
- Versión (commit):
- Auriculares o parlantes:

## Vocales (aprobado con ≥ 90 %: 5 de 5)

| # | Lo que oí | ¿Acierto? (sí / no) |
|---|-----------|---------------------|
| 1 | | |
| 2 | | |
| 3 | | |
| 4 | | |
| 5 | | |

Aciertos: __ / 5

## Palabras (aprobado con ≥ 70 %: 21 de 30)

| # | Lo que oí | ¿Acierto? (sí / no) |
|---|-----------|---------------------|
| 1 | | |
| 2 | | |
| 3 | | |
| 4 | | |
| 5 | | |
| 6 | | |
| 7 | | |
| 8 | | |
| 9 | | |
| 10 | | |
| 11 | | |
| 12 | | |
| 13 | | |
| 14 | | |
| 15 | | |
| 16 | | |
| 17 | | |
| 18 | | |
| 19 | | |
| 20 | | |
| 21 | | |
| 22 | | |
| 23 | | |
| 24 | | |
| 25 | | |
| 26 | | |
| 27 | | |
| 28 | | |
| 29 | | |
| 30 | | |

Aciertos: __ / 30

## Resultado

- Vocales: __ % — aprobado / no aprobado
- Palabras: __ % — aprobado / no aprobado

## Notas

Sonidos que se confunden (por ejemplo «b» por «d», «e» por «i»): se usan para ajustar la tabla
de fonemas de `crates/sinte-core/src/singer/phones.rs` (plan, «Riesgos», punto 3).
