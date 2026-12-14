# Quickstart: validar Sinte Sampler (014)

Guía para comprobar de punta a punta que la feature funciona. Los detalles de cada interfaz están en
[contracts/](contracts/) y los tipos en [data-model.md](data-model.md).

## Requisitos

- Toolchain del repositorio (`rust-toolchain.toml`) y, en Linux, las librerías de `LINUX_DEPS` de
  `.github/workflows/ci.yml`.
- Para el diálogo de archivo en Linux: un portal XDG (`xdg-desktop-portal`) en la sesión de escritorio.
- Un WAV de prueba. Se puede generar con el propio Sinte:

```bash
cargo run -p sinte-app -- render --note 69 la440.wav
```

## 1. Gates de calidad

```bash
make fmt lint test
```

```bash
make cov deny audit
```

Esperado: todo en verde; cobertura de `sinte-core` ≥ 85 % con el módulo `sampler` dentro.

## 2. Render offline (Historias 1 y 6, SC-1401, SC-1407)

```bash
cargo run -p sinte-app --bin sinte-sampler -- render --sample la440.wav --note 72 octava.wav
```

Esperado: `octava.wav` suena una octava por encima de `la440.wav` (ROOT por defecto = 60, así que la nota
72 dobla la velocidad). La prueba `sampler_pitch.rs` mide el tono con un error < 1 cent.

```bash
cargo run -p sinte-app --bin sinte-sampler -- render --preset "Warm Pad" --duration 5 a.wav
```

```bash
cargo run -p sinte-app --bin sinte-sampler -- render --preset "Warm Pad" --duration 5 b.wav
```

```bash
cmp a.wav b.wav
```

Esperado: `cmp` no muestra nada (archivos idénticos); el pad suena 5 s sin cortes en el loop.

## 3. Archivos no válidos (Historia 2, SC-1402)

```bash
cargo test -p sinte-preset --test wav_corpus
```

```bash
cargo run -p sinte-app --bin sinte-sampler -- render --sample Cargo.toml x.wav
```

Esperado: el corpus pasa entero; el segundo comando sale con el código 1 y el mensaje
«Cargo.toml no es un archivo WAV válido.», y no escribe `x.wav`.

## 4. App en tiempo real (Historias 1, 3, 4 y 5)

```bash
cargo run -p sinte-app --bin sinte-sampler
```

1. Arrastra `la440.wav` a la ventana: el panel SAMPLE muestra nombre, duración, canales, frecuencia y la
   forma de onda.
2. Toca teclas del teclado del ordenador: suena el sample transportado, también en acordes.
3. Pulsa LOAD y elige otro WAV mientras mantienes una nota: el cambio no produce chasquidos.
4. Arrastra `Cargo.toml`: aparece el error en el panel y sigue sonando el sample anterior.
5. Pon MODE en LOOP, LOOP START 30 %, LOOP END 70 % y mantén una nota: suena sin cortes.

Smoke sin pantalla (igual que en CI):

```bash
xvfb-run -a cargo run -p sinte-app --bin sinte-sampler -- --log-format json play --no-midi --screenshot sampler-smoke.ppm
```

## 5. Plugin (Historia 7)

```bash
cargo test -p sinte-plugin --test sampler_host
```

```bash
make plugin
```

Esperado: las pruebas de [contracts/plugin.md](contracts/plugin.md) pasan; el DAW lista «Sinte»,
«Sinte Drums» y «Sinte Sampler» en el mismo bundle. Carga un sample con LOAD, guarda el proyecto,
ciérralo y ábrelo: el sample vuelve a sonar. Mueve el WAV a otra carpeta y abre el proyecto: el
instrumento queda en silencio y el panel indica qué archivo falta.

## 6. Studio (Historia 9)

```bash
cargo run -p sinte-app --bin sinte-studio
```

Añade una pista SAMPLER, carga un sample desde su panel EDIT, graba unas notas, guarda el proyecto y
renderízalo dos veces con `sinte-studio render`: los dos WAV son idénticos.

## 7. Rendimiento (SC-1404, SC-1408)

```bash
cargo bench -p sinte-core --bench sampler
```

Esperado: 8 voces con el sample más largo admitido cuestan menos que Sinte con 8 voces
(`--bench engine`), y la prueba de carga de un WAV de 60 s termina en menos de 1 s en el equipo de
referencia.

## Resultado de la validación (T073, 2026-12-13)

Ejecutado en el contenedor de desarrollo (Linux, sin tarjeta de sonido; GUI con `xvfb-run`).

| Paso | Resultado |
|------|-----------|
| 1. Gates | `make fmt lint test cov deny audit` en verde. Cobertura de líneas de `sinte-core`: 95,9 % (`sampler/*` entre 86,7 % y 100 %, `voice_alloc.rs` 100 %). |
| 2. Render | `octava.wav`: 880,05 Hz frente a 440,00 Hz de `la440.wav` (0,09 cents de error). `a.wav` y `b.wav` («Warm Pad», 5 s) idénticos con `cmp`. |
| 3. Archivos no válidos | `wav_corpus`: 11 pruebas en verde. `render --sample Cargo.toml`: código 1, «Cargo.toml no es un archivo WAV válido.» y sin `x.wav`. Se corrigió que el mensaje salía dos veces (`#[error(transparent)]`). |
| 4. App | Smoke con `xvfb-run`: código 0, captura `sampler-smoke.ppm` escrita y `sample_loaded` en el log (sin audio en el contenedor: `audio_unavailable`). Los pasos 1–5 con ratón y teclado son manuales: pendientes con T075. |
| 5. Plugin | `sampler_host`: 6 pruebas en verde. `make plugin` genera `Sinte.clap` y `Sinte.vst3` con los tres instrumentos. La prueba en un DAW queda pendiente (T075). |
| 6. Studio | Cubierto por `studio_cli_e2e` (render determinista de un proyecto con pista SAMPLER, y sample borrado → aviso y silencio) y por una captura del Studio con una pista SAMPLER y «+ SAMPLER». |
| 7. Rendimiento | Ver [research.md](research.md) R14: el sampler cuesta 4,9 µs por bloque de 512 frames con 8 voces frente a 169 µs de Sinte; un WAV de 60 s estéreo se carga en 50–96 ms. |

**SC-1410** (una persona que no ha visto la app carga un sonido y toca una melodía en menos de 1 minuto)
necesita una persona y una pantalla real: queda pendiente junto con T075.
