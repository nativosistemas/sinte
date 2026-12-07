# Quickstart: validar Sinte Drums (009)

Requisitos: los de Sinte (ver README). Todo desde la raíz del repositorio.

## 1. Gates

```bash
make fmt lint test
```

Esperado: todo en verde. Las pruebas de Sinte no se han modificado (SC-909).

```bash
make cov
```

Esperado: `sinte-core`, que ahora incluye `drums`, ≥ 85 % de líneas.

## 2. Render determinista (US4, SC-903)

```bash
cargo run --release -p sinte-app --bin sinte-drums -- render --preset "808 Basic" --bars 4 --force a.wav
cargo run --release -p sinte-app --bin sinte-drums -- render --preset "808 Basic" --bars 4 --force b.wav
sha256sum a.wav b.wav
```

Esperado: los dos hashes son iguales y la duración es 4 compases a 120 BPM (8 s) + 1 s de cola.

```bash
cargo run -p sinte-app --bin sinte-drums -- render --bars 100 --tempo 40 x.wav
```

Esperado: código 2 y un mensaje en español sobre la duración máxima. No se crea `x.wav`.

## 3. Temporización y propiedades (SC-901, SC-902, SC-907)

```bash
cargo test -p sinte-core --test drums_timing --test drums_properties --release
```

Esperado: 10 min a 120 BPM / 48 kHz con y sin swing, error 0 frames. Proptest sin fallos (salida finita
y dentro de [-1, 1]). El pico crece con la velocidad.

## 4. App suelta (US1–US3, US8)

```bash
cargo run --release -p sinte-app --bin sinte-drums
```

1. Pulsa `espacio`: suena el patrón 1 del kit «Init» (vacío) y se mueve el indicador de paso.
2. Marca el kick en 1-5-9-13 y el closed hat en los pares: se oye en la siguiente pasada.
3. Clic de nuevo en un paso para ponerlo en acento: suena más fuerte. Sube SWING a 66 %: el hat cojea.
4. Pulsa `A`…`K`: suenan los 8 instrumentos. Con un pad MIDI, suave y fuerte se distinguen.
5. COPY, elige el patrón 2, PASTE y después CLEAR en el patrón 2: el patrón 1 no cambia.
6. SAVE como «Prueba», cierra, reabre y carga «Prueba»: todo está igual.

Smoke de la GUI (fuera del sandbox, ver memoria del proyecto):

```bash
cargo run -p sinte-app --bin sinte-drums -- play --no-midi --screenshot drums-smoke.ppm
```

## 5. Plugin (US5, SC-906)

```bash
cargo test -p sinte-plugin --test drums_host
make plugin
```

Esperado: los tests de contrato de [contracts/plugin.md](contracts/plugin.md) en verde, y `Sinte.clap`
con dos clases: «Sinte» y «Sinte Drums».

Prueba manual en un DAW, pendiente igual que en la spec 008:

1. Carga «Sinte Drums» en una pista: SEQ empieza en OFF y un clip con la nota 36 suena como KICK.
2. SEQ en ON y play en el compás 3 a 95 BPM: el patrón cuadra con la rejilla.
3. La nota 13 en el clip pasa al patrón 2 en el compás siguiente.
4. Guarda, cierra y reabre el proyecto: kit, patrones y SEQ se recuperan.

## Registro de ejecución (2026-11-15, Linux/WSL2, sin dispositivo de audio)

| Paso | Resultado |
|------|-----------|
| 1. `make fmt lint test` | ✅ Verde, con las pruebas de Sinte sin modificar. `make cov` no se pudo medir aquí porque `cargo-llvm-cov` no está instalado (lo mide CI). |
| 2. Render determinista | ✅ Dos renders de «808 Basic», 4 compases: 432 000 frames (8 s + 1 s), el mismo SHA-256 (`18d735af…51c9`). `--bars 100 --tempo 40` termina con código 2 y el mensaje «los compases pedidos duran 600.0 s; el máximo es 60 s», sin crear el archivo. |
| 3. Temporización y propiedades | ✅ `drums_timing` (10 min con swing 50, 66 y 75 %: 0 frames de error), `drums_properties` y los tests de velocidad. |
| 4. App suelta | ✅ Captura de pantalla del panel (smoke, fuera del sandbox). ⏳ **Pendiente**: escucharlo con audio real, cronometrar SC-908 con una persona y medir SC-904 en vivo (`stream_errors = 0`); aquí no hay dispositivo de audio. |
| 5. Plugin | ✅ `drums_host` (8 tests de contrato) y `make plugin`: `Sinte.clap` exporta `clap_entry`, `GetPluginFactory`, `ModuleEntry` y `ModuleExit`, y contiene `rs.sinte.sinte` y `rs.sinte.drums`. ⏳ **Pendiente**: la prueba en un DAW real (T082). |
