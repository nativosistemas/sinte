# Feature Specification: Polifonía

**Feature**: `003-polyphony` · **Estado**: implementado · **Fecha**: 2026-11-10

## Contexto

El motor es monofónico (prioridad a la última nota). Para tocar acordes, pads o armonías hace
falta polifonía, manteniendo el modo mono (legato) para bajos y leads.

## Historias de usuario

- **US1 (P1)**: Como músico quiero tocar acordes: cada nota suena con su propia envolvente y su propio
  filtro. *Aceptación*: C-E-G a la vez producen las tres frecuencias; soltar E solo apaga E.
- **US2 (P1)**: Quiero elegir MONO / POLY. MONO conserva el comportamiento actual (legato, prioridad a la
  última nota, mismo nivel).
- **US3 (P2)**: Si toco más notas que voces, la nota nueva suena siempre (robo de voz) sin clics duros.
- **US4 (P2)**: En POLY, HOLD funciona como "latch" de acordes: cada nota tocada queda sonando y al volver
  a tocarla se apaga; al desactivar HOLD se sueltan todas.

## Requisitos funcionales

- **FR-201**: `MAX_VOICES = 8` voces preasignadas (sin reservas en el hilo de audio). Cada voz tiene
  oscilador, envolvente de amplitud, filtro y envolvente de filtro propios; los parámetros son globales.
- **FR-202**: Parámetro `VOICE MODE` (Toggle): 0 = MONO, 1 = POLY (por defecto POLY).
- **FR-203**: Asignación en POLY: (1) si la nota ya ocupa una voz, se redispara esa voz; (2) si no, una
  voz libre; (3) si no, se roba la voz liberada (en release) más antigua; (4) si no, la más antigua.
  La voz robada redispara desde su nivel actual (sin saltos de envolvente).
- **FR-204**: Note Off apaga solo las voces pulsadas con esa nota; All Notes Off las libera todas.
- **FR-205**: Cambiar de modo libera todas las voces.
- **FR-206**: Ganancia por voz en POLY de −6 dB (`POLY_VOICE_GAIN`), suavizada al cambiar de modo.
  Limitador suave a la salida (lineal hasta `MASTER_LIMITER_KNEE`, asíntota 1) para que los acordes no
  recorten de forma dura. La salida sigue finita y en `[-1, 1]`.
- **FR-207**: GUI: selector MONO / POLY bajo la rejilla de formas de onda; el medidor muestra las voces
  activas; HOLD en POLY retiene varias notas (US4).

## Fuera de alcance

Velocity, glide/portamento, unison, número de voces configurable.

## Criterios de éxito

- **SC-201**: Tests de integración: acorde, Note Off selectivo, robo de voz, redisparo de la misma nota,
  cambio de modo y nivel de MONO idéntico al motor anterior.
- **SC-202**: Propiedad: salida finita y acotada para cualquier combinación de parámetros y eventos.
- **SC-203**: 8 voces con filtro en movimiento < 5 % de un núcleo a 48 kHz (benchmark).
