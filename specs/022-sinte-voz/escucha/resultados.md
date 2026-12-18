# Prueba de escucha de Sinte Voz (SC-2204)

Una sola persona, el autor del proyecto, escucha y anota lo que oye **sin mirar** los `.json` de
esta carpeta (ahí está la respuesta). Ver `quickstart.md`, paso 8.

```bash
make voz-escucha        # un WAV por partitura de esta carpeta, en target/escucha
```

Preset Init, dialecto rioplatense, 48 kHz, todas las palabras en La 3. Aprobado: 5 de 5 vocales y
al menos 21 de 30 palabras (70 %).

## Ronda 1 — 2026-12-17, versión de la spec 022 (`ceaff7b`)

### Vocales: 5 de 5 (100 %) — aprobado

| # | Cantada | Oída | ¿Acierto? |
|---|---------|------|-----------|
| 1 | e | e | sí |
| 2 | a | a | sí |
| 3 | u | u | sí |
| 4 | i | i | sí |
| 5 | o | o | sí |

### Palabras: 9 de 30 (30 %) — no aprobado

| # | Cantada | Oída | ¿Acierto? |
|---|---------|------|-----------|
| 1 | libro | rio | no |
| 2 | calle | calle | sí |
| 3 | río | rio | sí |
| 4 | queso | peso | no |
| 5 | nube | nube | sí |
| 6 | mano | nebado | no |
| 7 | barco | barco | sí |
| 8 | pollo | solo | no |
| 9 | zapato | sabado | no |
| 10 | fuego | juego | no |
| 11 | gato | dado | no |
| 12 | verde | jueves | no |
| 13 | flor | floy | no |
| 14 | dedo | luego | no |
| 15 | jarra | carga | no |
| 16 | perro | pedro | no |
| 17 | boca | boca | sí |
| 18 | leche | jueves | no |
| 19 | luna | duda | no |
| 20 | silla | vida | no |
| 21 | tren | ? | no |
| 22 | mesa | rueda | no |
| 23 | rojo | ? | no |
| 24 | agua | cuacua | no |
| 25 | noche | noche | sí |
| 26 | cielo | cielo | sí |
| 27 | casa | plata | no |
| 28 | pan | pan | sí |
| 29 | sol | sol | sí |
| 30 | miel | piel | no |

### Qué se confundió

- **Oclusivas sordas → sonoras o de otro lugar**: gato → dado, zapato → sábado, queso → peso.
- **Nasales y /l/ → oclusivas**: miel → piel, luna → duda, libro → río.
- **Vibrante múltiple → «dr»**: perro → pedro.
- **/f/ → /x/**: fuego → juego.
- Las vocales se oyen bien también dentro de las palabras.

### Qué se cambió (rama `022-calibrar-consonantes`)

Medido con un análisis espectral por tramos de 10 ms y fijado en tests
(`formant.rs` → `calibration`, `tests/singer_articulation.rs`):

1. **Nivel y formantes por separado**: el nivel pasa de un fonema a otro en 6 ms
   (`SINGER_LEVEL_RAMP_MS`) y los formantes en 55 ms (`TRANSITION_CV_MS`). *(Después de la
   ronda 2: 20 ms y 40 ms.)*
2. **Transición VC anticipada** (45 ms, profundidad 0,75). *(Quitada después de la ronda 2.)*
3. **Locus por lugar**: labial F2 800, dental F2 1700 / F3 2700, velar con F2 y F3 juntos
   (2000 / 2250). Antes el velar y el dental casi no se distinguían y las oclusiones sordas usaban
   todas el locus dental.
4. **Explosiones con color propio** (pasabanda de 4.º orden): /p/ grave (≈ 1,7 kHz), /k/ media
   (≈ 2,5 kHz), /t/ aguda (≈ 7,7 kHz), entre −14 y −10 dB respecto de /a/; explosiones más largas
   (p 15 ms, t 15 ms, k 25 ms).
5. **Nasales**: murmullo grave más fuerte (−8 dB) y más amortiguado arriba. **/l/**: F2 más bajo y
   F2–F3 más anchos. **/r/ y /rr/**: golpes más cortos (20 ms) y menos profundos. *(Nasales y /l/
   corregidas en la comparación 3.)*
6. **/f/** débil y aguda (−19 dB, ≈ 9 kHz); **/x/** media (≈ 2,5 kHz, −14 dB).

## Ronda 2 — 2026-12-17: «no se entiende, está peor»

La lista de `palabras-2.json` no se puntuó: el autor la oyó peor que la ronda 1. Como la ronda 2
cambiaba varias cosas a la vez, se compararon variantes con palabras ya conocidas (preferencia,
no inteligibilidad), sin decir cuál era cuál.

### Comparación 1 — gato, queso, luna, miel, perro, fuego

| Variante | Qué tenía | Voto |
|----------|-----------|------|
| ronda 1 | la versión de la spec 022 | mal |
| ronda 2 sin anticipación | nivel de golpe (6 ms), CV 55 ms | mal |
| ronda 2 sin anticipación, entrada suave | nivel 20 ms, CV 40 ms | mejor |
| ronda 2 completa | anticipación VC + nivel de golpe | mejor |

### Comparación 2 — las mismas palabras

| Variante | Voto |
|----------|------|
| entrada suave sin anticipación | **la mejor** |
| entrada suave con anticipación | — |
| ronda 2 completa | — |

Decisión: nivel en 20 ms (`SINGER_LEVEL_RAMP_MS`), formantes CV en 40 ms y **sin anticipación VC**
(se quitó el mecanismo). Las palabras que más costaron en todas las variantes: **queso** y **luna**.

### Comparación 3 — queso, luna, cola, lino, nuca, canela

| Variante | Voto |
|----------|------|
| la ganadora de la comparación 2 | — |
| más: /l/ clara (F2 1600 Hz, −1,5 dB), nasales con F2–F3 presentes, barra sonora de /b d g/ más baja (−20 dB), explosión de /k/ más aguda (2,3–3,1 kHz) y más larga (30 ms) | **la mejor** |

## Ronda 3 — palabras nuevas (`palabras-3.wav`)

30 palabras que no aparecieron en ninguna ronda ni comparación anterior.

Fecha: · Versión (commit): · Auriculares o parlantes:

| # | Lo que oí | ¿Acierto? |
|---|-----------|-----------|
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
