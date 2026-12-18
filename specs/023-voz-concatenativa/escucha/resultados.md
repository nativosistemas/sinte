# Prueba de escucha con banco (SC-2301)

Ronda con un banco de voz cargado desde una carpeta del usuario (el banco no está en el repo).
`make voz-escucha-banco BANCO=<carpeta>` deja `vocales.wav` y `palabras.wav` en
`target/escucha-banco`. Se escuchan sin mirar los `.json` y se anota lo que se oye.

Objetivo: ≥ 21 de 30 palabras (70 %). Con formantes (spec 022) fueron 9/30 y 13/30.

## Ronda 1 — Camila Melodía Act2.4 (JA VCV, prueba local)

- Vocales: o, a, u, e, i → 5/5.
- Palabras: 18/30 (60 %; «tuvo» por «tubo» cuenta como acierto). Bien: taza, jarra, queso, tema,
  casa, hilo, mano, dedo, silla, beso, vela, tubo, cine, mesa, perro, pelo, llama, zorro.
  Mal: fuego (feo), moto (?), loma (paloma), nota (canoa), pico (amigo), cero (museo), gato (?),
  lupa (comida), luna (?), lima (amiga), cubo (?), bala (?).
- Causa principal: seis respuestas tienen una sílaba de más al principio. Tras un silencio, el
  último fragmento de la palabra anterior seguía sostenido y volvía a oírse mientras subía el
  nivel del ataque nuevo (200 ms antes de la nota). Corregido: un ataque tras silencio corta lo
  que quedaba de la frase anterior (test `a_new_phrase_does_not_replay_the_previous_vowel`).

## Ronda 2 — Camila, con la corrección

Palabras nuevas (`palabras-2.json`).

- Palabras: _pendiente_
