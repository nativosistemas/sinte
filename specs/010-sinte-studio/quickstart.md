# Quickstart: Sinte Studio (010)

```bash
cargo run --release -p sinte-app --bin sinte-studio          # abre el estudio
```

1. Pulsa **+ DRUMS** y **+ SINTE**. La última pista añadida queda seleccionada (resaltada).
2. Toca: `A S D F G H J K` disparan la caja si la pista DRUMS está seleccionada; con la SINTE, la fila
   `A W S E D F T G Y H U J K O L` es un piano (`Z`/`X` cambian de octava). También sirve un teclado MIDI.
3. Activa **METRO**, selecciona la pista DRUMS y pulsa **REC** (o `R`). Toca un ritmo y pulsa **STOP**
   (`espacio`): aparece un clip. Selecciona la SINTE, vuelve al inicio con **⏮** y graba un bajo encima.
4. Arrastra clips, **DUP** (`Ctrl+D`) para repetir, **UNDO** (`Ctrl+Z`) si te equivocas.
5. **EDIT** abre el panel de la pista (presets, perillas); **ARRANGE** vuelve.
6. **SAVE** con un nombre y **EXPORT**: el WAV queda en `<datos>/projects/<nombre>.wav`.

Sin pantalla:

```bash
cargo run --release -p sinte-app --bin sinte-studio -- render mi-cancion.json mi-cancion.wav
```
