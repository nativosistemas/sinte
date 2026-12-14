# Contract: Plugin «Sinte Sampler» (CLAP / VST3)

| Aspecto | Valor |
|---------|-------|
| Id CLAP | `rs.sinte.sampler` (nunca cambia) |
| Nombre | «Sinte Sampler» · vendedor y versión como «Sinte» |
| Características | `instrument`, `sampler`, `stereo` |
| Bundle | el mismo `Sinte.clap` / `Sinte.vst3`, con una tercera clase en la fábrica |
| Puertos | 1 entrada de notas (CLAP + MIDI), 1 salida de audio estéreo `f32` |
| Parámetros | 32, id = `SamplerParamId::index()`; módulos Playback, Amp, Filter, Effects, Output |
| Valor del anfitrión | igual que en Sinte (spec 008, FR-803) |
| Estado | el preset con la **ruta** del sample ([preset-format.md](preset-format.md#estado-del-plugin)) |
| Editor | el panel de `sinte_gui::sampler`, misma escala 60–400 %; carga solo con LOAD (research R8) |

## Ciclo de vida

| Momento | Hilo | Qué pasa con el sample |
|---------|------|------------------------|
| `init` | principal | crea `SamplerShared` y `SampleLoader` (arranca el hilo `sample-loader`) |
| `activate(sr)` | principal | crea `Sampler` a `sr` con `set_sample_immediate(loader.current())`; conecta el `SampleLink` nuevo al loader |
| `process` | audio | aplica como mucho un swap por bloque (regla del data-model); nunca suelta un `Arc` |
| `state.load` | principal | aplica los parámetros y llama a `load_now(sample)` (síncrono, < 1 s); si falla, aplica el resto y deja `Missing`/`Failed` |
| LOAD en el editor | principal | `rfd` modal → `request(Path)` (asíncrono) |
| `deactivate` / `destroy` | principal | el loader vacía la cola de retiro y termina su hilo |

## Pruebas de contrato (anfitrión `clack-host` en proceso)

1. La fábrica lista tres plugins. «Sinte» y «Sinte Drums» mantienen su descriptor y sus parámetros
   exactamente igual.
2. Con un sample de 1 kHz y ROOT 60, la nota 72 da 2 kHz (± 1 cent) a 44,1 y 96 kHz.
3. Ida y vuelta del estado: guardar, crear otra instancia, cargar y renderizar ⇒ mismos bytes.
4. Estado con una ruta que no existe ⇒ parámetros aplicados, silencio, `status = Missing`.
5. Estado inválido, de más de 64 KiB, o de Sinte/Drums ⇒ rechazado sin cambios.
6. `process` no reserva ni libera memoria ni toma locks, incluso con 50 swaps de sample pedidos durante
   el render (mismo contador que la spec 008).
