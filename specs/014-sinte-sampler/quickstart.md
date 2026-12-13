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
