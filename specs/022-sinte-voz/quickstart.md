# Quickstart: validar Sinte Voz (022)

Guía para comprobar de punta a punta que la feature funciona. Los formatos están en
[contracts/file-formats.md](contracts/file-formats.md) y la sintaxis de la letra, en
[contracts/lyric-syntax.md](contracts/lyric-syntax.md).

## Requisitos

Los mismos que el resto del workspace (ver `README.md`). Además, para medir formantes en la prueba
manual: Praat o cualquier analizador LPC.

```bash
make fmt lint test
```

## 1. Silabeo y fonemas (Historia 2, SC-2203)

```bash
cargo test -p sinte-core --test singer_syllables      # tabla de ≥ 200 palabras
cargo run -p sinte-app --bin sinte-voz -- phonemes "canción de cuna"
cargo run -p sinte-app --bin sinte-voz -- phonemes "yo me llamo"
```

Esperado: `can·ción`, y `ʒ o` / `ʒ a m o` en la segunda (RIOPLATENSE es el dialecto por defecto; con `--dialect neutro`, `ʝ o` / `ʝ a m o`).

## 2. Render de una partitura (Historia 1, SC-2201, SC-2205)

Crear `cielito.json` con el ejemplo de [file-formats.md](contracts/file-formats.md#partitura-sinte-voz-score-v1)
y:

```bash
cargo run --release -p sinte-app --bin sinte-voz -- render cielito.json a.wav
cargo run --release -p sinte-app --bin sinte-voz -- render cielito.json b.wav --force
cmp a.wav b.wav && echo idénticos
```

Esperado: código 0, `idénticos`, y una voz afinada que se entiende. Las pruebas automáticas
(`cargo test -p sinte-core --test singer_pitch --test singer_render`) comprueban la afinación a
±5 cents, el inicio de la vocal en el tiempo de la nota y el render en bloques.

## 3. Vocales (SC-2202)

```bash
cargo test -p sinte-core --test singer_formants
```

Renderiza cada vocal sostenida con FORMANT = 0 y mide F1 y F2 con LPC dentro del test. Esperado:
cada uno dentro del ±10 % de la tabla de research R5.

## 4. Expresión (Historia 3)

```bash
cargo test -p sinte-core --test singer_expression     # vibrato, portamento, FORMANT, BREATH, velocidad
for p in Init Tenor Soprano Susurro; do
  cargo run --release -p sinte-app --bin sinte-voz -- render cielito.json "$p.wav" --preset "$p" --force
done
```

Escuchar los cuatro WAV: el Susurro no tiene altura, la Soprano suena más chica y el Tenor tiene más
vibrato que Init.

## 5. Panel y canto en vivo (Historia 4)

```bash
cargo run --release -p sinte-app --bin sinte-voz -- play --lyric "do-re-mi"
```

Tocar `A`, `S`, `D` y luego `F`: canta «do», «re», «mi» y vuelve a «do», con la sílaba resaltada.
RESET vuelve al principio. Smoke automático en CI: `make voz-smoke` (`--screenshot`).

## 6. Studio (Historia 5)

```bash
make studio-run
```

**+ DRUMS**, **+ VOZ**, grabar una melodía en la pista VOZ, **EDIT** → escribir la letra del clip,
**SAVE**, **EXPORT**. Prueba automática: `cargo test -p sinte-preset --test singer_studio`
comprueba que la voz exportada desde un proyecto es idéntica al render de la misma partitura con
`sinte-voz render`.

## 7. MCP (Historia 6)

```bash
cargo test -p sinte-mcp --test protocol -- voz
```

## 8. Prueba de escucha (SC-2204, manual)

1. `make voz-escucha` (o `cargo run --release -p sinte-app --bin sinte-voz -- render specs/022-sinte-voz/escucha/vocales.json vocales.wav`
   y `… escucha/palabras.json palabras.wav`): 5 vocales sueltas en orden aleatorio fijo y 30 palabras
   en una sola nota, en `target/escucha`.
2. El autor del proyecto escucha y escribe lo que oye, sin ver la lista.
3. Aprobado si acierta al menos el 90 % de las vocales y el 70 % de las palabras. El resultado
   se anota en `specs/022-sinte-voz/escucha/resultados.md`.

## 9. Rendimiento (SC-2207)

```bash
cargo bench -p sinte-core --bench singer
```

Esperado: un bloque de 128 frames a 48 kHz, con todos los efectos, en menos del 10 % de su duración
(267 µs) en la máquina de referencia.
