# Quickstart: Sinte Drums en el navegador (016)

## Requisitos (una vez)

Los de la [spec 015](../015-web-wasm/quickstart.md): el target `wasm32-unknown-unknown` y
`wasm-bindgen-cli` con la versión de `wasm-bindgen` en `Cargo.lock`.

## Construir y abrir

```bash
make web                                   # genera target/web (portada, osc/, drums/)
python3 -m http.server -d target/web 8080  # cualquier servidor estático vale
```

Abrir <http://localhost:8080>, elegir **Sinte Drums** y pulsar **Empezar**. También se puede bajar el
artefacto `sinte-drums-web` de un run del CI y servir esa carpeta.

## Comprobación manual (navegador real)

1. La portada muestra Sinte Osc y Sinte Drums con sus iconos; los dos enlaces abren su programa.
2. En Sinte Drums, antes del clic no suena nada y el botón pasa de «Cargando…» a «Empezar».
3. Tras el clic se ve el panel con SEQ encendido y la cabecera muestra `… · 48000 Hz`.
4. La barra espaciadora (o PLAY) hace sonar el patrón; STOP lo para. `A S D F G H J K` disparan los
   instrumentos.
5. Con un controlador MIDI: el navegador pide permiso (sin SysEx); las notas de percusión General MIDI
   disparan los instrumentos y la cabecera muestra el puerto.
6. Guardar un kit, recargar la página y cargarlo: recupera patrón, tempo y sonidos. Los presets de
   Sinte Osc no aparecen en la lista de kits.
7. En la consola aparecen `app_started` con `program=drums`, `audio_stream_started` y `preset_store`
   con `prefix=sinte-drums/kits/`.
