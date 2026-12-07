# Contrato: CLI `sinte-studio`

| Comando | Efecto | Salida |
|---------|--------|--------|
| `sinte-studio [play] [--project <ruta>] [--no-midi] [--midi-port <p>] [--metrics-interval <s>] [--screenshot <ppm>]` | abre el estudio | 0 / 1 |
| `sinte-studio render <proyecto.json> <salida.wav> [--tail <s>=2] [--sample-rate <hz>=48000] [--force]` | exporta | 0; 1 E/S; 2 uso |
| `sinte-studio devices` | lista audio y MIDI | 0 |

`render` imprime `<salida>: <frames> frames, <hz> Hz, 2 canales, f32 (<ms> ms)`.
Errores de uso (código 2): extensión distinta de `.wav`, directorio inexistente, archivo existente sin
`--force`, frecuencia no admitida, cola fuera de 0–30 s, proyecto inválido, proyecto sin clips, canción > 30 min.
Opciones globales `--log-format pretty|json`, `--log-level`.
