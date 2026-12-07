# Quickstart: validación de la feature 001

## Prerrequisitos

- Rust según `rust-toolchain.toml` (rustup lo instala solo).
- Linux: `sudo apt install libasound2-dev pkg-config libxkbcommon-dev libgl1-mesa-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libwayland-dev`
- Opcional: `cargo install cargo-deny cargo-audit cargo-llvm-cov`

## Validaciones

| # | Escenario | Comando | Resultado esperado |
|---|-----------|---------|--------------------|
| 1 | Gates locales | `make ci` | fmt, clippy, tests, deny y audit en verde |
| 2 | Pirámide de tests | `cargo test --workspace` | unit + integración + e2e pasan |
| 3 | US3 render | `cargo run -p sinte-app -- render --note 69 --waveform saw out.wav` | código 0, `out.wav` estéreo 48 kHz de 1 s |
| 4 | US3 validación | `cargo run -p sinte-app -- render --seconds 1000 x.wav` | código 2, mensaje de rango |
| 5 | US3 determinismo | renderizar dos veces con `--waveform noise --seed 7` y comparar con `cmp` | archivos idénticos |
| 6 | US1 tocar | `cargo run --release -p sinte-app` y mantener `A` | C4 audible; `H` = A4 |
| 7 | US2 modelar | con `H` pulsada, COARSE a +12 | sube una octava sin saltos |
| 8 | US4 logs | `cargo run -p sinte-app -- --log-format json play --metrics-interval 2` | líneas JSON `audio_stream_started` y `engine_metrics` |
| 9 | US4 sin audio | ejecutar sin dispositivo (p. ej. contenedor) | GUI abre con "Sin audio" y log `audio_unavailable` |
| 10 | SC-002 rendimiento | `cargo bench -p sinte-core` | `engine_render_512` < 50 µs |

Contratos de referencia: [cli.md](./contracts/cli.md), [logging-events.md](./contracts/logging-events.md),
[core-api.md](./contracts/core-api.md). Modelo de datos: [data-model.md](./data-model.md).
