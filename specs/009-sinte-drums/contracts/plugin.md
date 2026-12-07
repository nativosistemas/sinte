# Contract: Plugin «Sinte Drums» (CLAP / VST3)

| Aspecto | Valor |
|---------|-------|
| Id CLAP | `rs.sinte.drums` (nunca cambia) |
| Nombre | «Sinte Drums» · vendedor y versión como «Sinte» |
| Características | `instrument`, `drum-machine`, `stereo` |
| Bundle | el mismo `Sinte.clap` / `Sinte.vst3` que «Sinte», con dos clases (research R3; plan B: bundle propio) |
| Puertos | 1 entrada de notas (CLAP + MIDI), 1 salida de audio estéreo `f32` |
| Parámetros | 62, id = `DrumParamId::index()`; módulo = pista (Kick … Rim), Sequencer u Output |
| Valor del anfitrión | igual que en Sinte (spec 008, FR-803): continuos normalizados `0..1` con la curva de su perilla, discretos con su entero |
| Estado | ver [preset-format.md](preset-format.md#estado-del-plugin) |
| Editor | el panel de `sinte_gui::drums`, con tamaño base propio y la misma escala 60–400 % |

## Eventos dentro del bloque (exactos a la muestra)

| Evento | Efecto |
|--------|--------|
| Note On de una nota del mapa GM (36 38 39 42 46 45 50 37, FR-920) | golpe de la pista con su velocidad (`0..1` → 1..=127) |
| Note On 12–27 | patrón en espera 1–16 (FR-924); no suena |
| Note Off, choke, otras notas | se ignoran |
| Cambio de parámetro | se aplica en su frame; `pattern` sigue la regla de FR-911 |
| Transporte (en `process` y en eventos de transporte) | `HostTransport` saneado → secuenciador (research R5) |

Sin información de transporte: el reloj propio, con `tempo` y el botón PLAY del panel.

## Pruebas de contrato (anfitrión `clack-host` en proceso)

1. La fábrica lista dos plugins. «Sinte» mantiene su descriptor y sus 35 parámetros exactamente igual (SC-909).
2. A 95 BPM, arrancando en el compás 3, el paso 1 cae en el frame del tiempo 1 del compás 3.
3. Un cambio de tempo a mitad de bloque y un salto atrás de bucle: los frames esperados se cumplen, sin
   golpes duplicados.
4. Con el transporte parado o `seq = 0`, el secuenciador no dispara y las notas MIDI sí suenan.
5. La nota 13 a mitad de compás hace que el patrón 2 empiece en el compás siguiente.
6. Ida y vuelta del estado. Un estado inválido, de más de 64 KiB o de Sinte se rechaza sin cambios.
7. `process` no reserva memoria ni toma locks (mismo contador de reservas que la spec 008).
