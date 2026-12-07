# Research: Sinte Studio (010)

## R1 — ¿Crate nuevo o módulos en los existentes?

**Decisión**: módulos `studio` en `sinte-core`, `sinte-preset`, `sinte-gui` y `sinte-app`.
**Razón**: el reparto por capas del Principio V ya separa DSP puro, formato, GUI y composición; un crate
nuevo duplicaría lints, CI y gates de cobertura sin aportar aislamiento (la spec 009 decidió lo mismo).
**Alternativas**: crate `sinte-studio` (rechazado: mezclaría capas o necesitaría cuatro crates nuevos).

## R2 — Unidad de tiempo

**Decisión**: posiciones en ticks `u64` con 960 por negra; compás de 4 negras.
**Razón**: las posiciones musicales sobreviven a un cambio de tempo (US2-7); 960 es divisible por 2, 3, 4,
5, 6 y 8, y a 300 BPM y 96 kHz un tick son 20 frames: más fino que cualquier bloque de entrada.
**Conversión**: la del secuenciador de la caja (R4/R5 de la spec 009): frame absoluto desde un ancla,
nunca sumando duraciones ⇒ 0 frames de error acumulado.

## R3 — Ranuras con los dos motores ya creados

**Decisión**: cada una de las 8 ranuras tiene un `Engine` y un `DrumMachine` creados antes del stream y un
tipo atómico.
**Razón**: añadir o cambiar una pista no reserva nada ni mueve motores entre hilos. Memoria: ~1,6 MB por
`Engine` (delay de 2 s a 96 kHz) ⇒ < 16 MB en total, aceptable en escritorio.
**Alternativas**: enviar `Box<dyn Instrument>` por cola (rechazado: `dyn` en RT y devolver los motores viejos
para soltarlos; más complejidad sin beneficio para 8 ranuras).

## R4 — Cómo llega el arreglo al audio

**Decisión**: la GUI compila el arreglo a `Song` (por pista: `Vec<SongEvent{tick, event}>` ordenado) y la envía
en `Box<Song>` por `rtrb` (capacidad 4). El audio la intercambia por la actual y devuelve la vieja por otra
cola `rtrb` de capacidad 4; la GUI la suelta. El audio solo saca una `Song` nueva cuando hay hueco en la cola
de vuelta (`Producer::slots() > 0`), así que nunca tiene que soltarla él.
**Razón**: sin locks ni reservas en el audio, sin dependencias nuevas (`rtrb` ya está), y la GUI puede mandar
un arreglo nuevo a cada edición (pocas por segundo).
**Alternativas**: arcos atómicos (`arc-swap`, rechazado: dependencia nueva y el `drop` del último `Arc` podría
caer en el audio); eventos sueltos por cola (rechazado: buscar posición exige la lista entera).

## R5 — Formato de proyecto

**Decisión**: JSON `{"format":"sinte-studio-project","version":1,...}`; el sonido de cada pista es el objeto
JSON del preset de su tipo (`sinte-preset` v1 o `sinte-drums-kit` v1) incrustado tal cual, más `seq` en las
DRUMS. Notas como arrays `[offset, length, note, velocity]` para que 65 536 notas quepan en 4 MiB.
**Razón**: reutiliza la validación y la compatibilidad de los formatos de preset; legible y diff-able.

## R6 — Teclado

**Decisión**: en ARRANGE, las teclas de nota siguen el mapa de la pista seleccionada (`keyboard.rs` para
SINTE, `drums::keys` para DRUMS); `espacio` = PLAY/STOP, `R` = REC (no es tecla de nota en ninguno de los dos
mapas), `Ctrl+Z`, `Ctrl+Shift+Z`, `Ctrl+D`, `Supr`. En EDIT, el panel incrustado atiende sus teclas (en Sinte,
`espacio` es HOLD) y el estudio solo los atajos con `Ctrl`; PLAY/STOP queda en su botón.
