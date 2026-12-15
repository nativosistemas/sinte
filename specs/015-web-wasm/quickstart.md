# Quickstart: Sinte Osc en el navegador (015)

## Requisitos (una vez)

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked   # la versión de wasm-bindgen en Cargo.lock
```

## Construir y abrir

```bash
make web                                   # genera target/web
python3 -m http.server -d target/web 8080  # cualquier servidor estático vale
```

Abrir <http://localhost:8080>, pulsar **Empezar** y tocar.

## Comprobación manual (navegador real)

1. Antes del clic no suena nada y el botón pasa de «Cargando…» a «Empezar».
2. Tras el clic se ve el panel y la cabecera muestra `… · 48000 Hz`.
3. La fila `A S D F…` y el teclado en pantalla tocan notas; las perillas cambian el sonido.
4. Con un teclado MIDI: el navegador pide permiso (sin SysEx) y, al aceptarlo, la cabecera muestra el
   puerto y las notas suenan. Desconectar y volver a conectar el teclado no exige recargar.
5. Guardar un preset, recargar la página y cargarlo: recupera el sonido.
6. En las herramientas del navegador (consola) aparecen `app_started`, `audio_stream_started`,
   `preset_store` y, con MIDI, `midi_connected`.

## Comprobación automática usada en esta spec

En el entorno de desarrollo no había un navegador con WebGL, así que se cargó el sitio generado en
`jsdom` con un `AudioContext` y un `requestMIDIAccess` falsos que graban lo que reciben (script fuera del
repositorio). Resultado (2026-12-14):

- el botón pasa a «Empezar»; el clic crea un `AudioContext` a 48 000 Hz y llama a `resume()`;
- `audio_stream_started` con 2 canales, `f32` y 1024 frames;
- `requestMIDIAccess` con `sysex: false`; `midi_connected` con 1 entrada;
- `preset_store` con `localStorage`;
- silencio (pico 0,0) → nota MIDI 69 (pico 0,28) → nota soltada (pico 0,0);
- el panel no abre por falta de WebGL en `jsdom` y la portada muestra el mensaje previsto.
