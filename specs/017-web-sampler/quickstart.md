# Quickstart: Sinte Sampler en el navegador (017)

## Requisitos (una vez)

Los de la [spec 015](../015-web-wasm/quickstart.md).

## Construir y abrir

```bash
make web                                   # genera target/web (portada, osc/, drums/, sampler/)
python3 -m http.server -d target/web 8080
```

Abrir <http://localhost:8080>, elegir **Sinte Sampler** y pulsar **Empezar**. También sirve el artefacto
`sinte-sampler-web` de un run del CI.

## Comprobación manual (navegador real)

1. La portada muestra Sinte Sampler; su enlace abre la página del sampler.
2. Tras el clic, el panel muestra «Init» con su sample de fábrica y `A S D F…` lo tocan.
3. LOAD abre el selector; elegir un WAV lo carga (nombre y forma de onda) y suena. Cancelar no cambia nada.
4. Soltar un WAV sobre el panel lo carga igual.
5. Un archivo que no es WAV muestra el error y sigue sonando el sample anterior.
6. Guardar un preset, recargar la página y cargarlo: parámetros aplicados y sample que falta; LOAD del
   mismo WAV lo hace sonar.
7. Con un controlador MIDI: el navegador pide permiso y las notas tocan el sampler.
8. En la consola: `app_started` con `program=sampler`, `audio_stream_started`, `preset_store` con
   `prefix=sinte-sampler/presets/` y `sample_loaded` al cargar.
