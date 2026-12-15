# Quickstart: Sinte Studio en el navegador (018)

## Requisitos (una vez)

Los de la [spec 015](../015-web-wasm/quickstart.md).

## Construir y abrir

```bash
make web                                   # genera target/web (portada, osc/, drums/, sampler/, studio/)
python3 -m http.server -d target/web 8080
```

Abrir <http://localhost:8080>, elegir **Sinte Studio** y pulsar **Empezar**. También sirve el artefacto
`sinte-studio-web` de un run del CI.

## Comprobación manual (navegador real)

1. La portada muestra Sinte Studio; su enlace abre la página del estudio.
2. Tras el clic se abre el estudio vacío. Añadir una pista SINTE, grabar unas notas con el teclado y
   reproducirlas.
3. Añadir una pista DRUMS y una SAMPLER; en EDIT aparecen sus paneles con presets o kits de fábrica y los
   guardados en Sinte Osc, Drums o Sampler web.
4. En la pista SAMPLER, LOAD (o soltar un WAV) lo carga y suena.
5. SAVE con un nombre; recargar la página; el proyecto está en la lista y se abre igual, con la pista
   SAMPLER marcando que falta el sample hasta volver a cargarlo.
6. EXPORT descarga `<proyecto>.wav`; se abre en un reproductor y suena como en el estudio.
7. Con un controlador MIDI: el navegador pide permiso y las notas tocan la pista seleccionada.
8. En la consola: `app_started` con `program=studio`, `audio_stream_started`, `preset_store` por cada
   prefijo, `studio_project_saved` con `path=navegador` y `studio_export_finished` al exportar.
