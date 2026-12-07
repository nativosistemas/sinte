# Feature Specification: Filtro resonante con envolvente propia

**Feature**: `002-resonant-filter` · **Estado**: implementado · **Fecha**: 2026-11-10

## Contexto

Sinte Osc tiene un oscilador con ADSR de amplitud. Sin filtro, las formas de onda ricas en armónicos
(sierra, cuadrada, pulso) suenan siempre "crudas". El filtro con envolvente es lo que convierte el
oscilador en un sintetizador sustractivo.

## Historias de usuario

- **US1 (P1)**: Como músico quiero un filtro paso bajo con CUTOFF y RESONANCE para oscurecer o
  enfatizar el timbre. *Aceptación*: con LP a 500 Hz una sierra a 110 Hz pierde la mayoría de la energía
  por encima de 2 kHz; con resonancia alta aparece un pico audible en el corte.
- **US2 (P1)**: Quiero una envolvente ADSR propia del filtro con cantidad bipolar (ENV AMT) para hacer
  "pluck", barridos y bajos percusivos. *Aceptación*: con CUTOFF bajo, ENV AMT positivo y SUSTAIN de filtro
  a 0, el brillo es máximo al ataque y decae.
- **US3 (P2)**: Quiero elegir el modo LP / BP / HP sin clics al cambiarlo.
- **US4 (P2)**: Quiero seguimiento de teclado (KEY TRK) para que el timbre sea homogéneo en el teclado.
- **US5 (P3)**: Quiero ver la curva de respuesta del filtro en el panel.

## Requisitos funcionales

- **FR-101**: Filtro de estado variable de 2 polos (12 dB/oct) por canal, modos LP, BP y HP.
- **FR-102**: CUTOFF 20 Hz – 20 kHz, curva logarítmica; el corte efectivo se satura a
  `[20 Hz, 0,45·fs]` tras sumar las modulaciones.
- **FR-103**: RESONANCE 0–100 % ↦ Q de 0,707 (Butterworth) a 12 en escala exponencial; sin
  autooscilación. BP normalizado (ganancia de pico 1).
- **FR-104**: ENV AMT −100 %…+100 % ↦ ±8 octavas sobre el corte, escaladas por el nivel de la
  envolvente del filtro.
- **FR-105**: KEY TRK 0–100 %: al 100 % el corte sigue al pitch 1:1 (centro en C4 = MIDI 60).
- **FR-106**: Envolvente del filtro F ATTACK / F DECAY / F SUSTAIN / F RELEASE con los mismos rangos y
  comportamiento que la de amplitud (FR-005), disparada por las mismas puertas.
- **FR-107**: Todos los parámetros continuos se suavizan (corte en dominio logarítmico); el cambio de modo
  se funde entre salidas (sin clics).
- **FR-108**: Saturación suave a la salida del filtro (lineal hasta 1,0, asíntota 1,4) para que la
  resonancia no produzca recorte duro. La salida del motor sigue siendo finita y en `[-1, 1]` (FR-008).
- **FR-109**: Valores por defecto: LP, 20 kHz, resonancia 0, ENV AMT 0, KEY TRK 0 ⇒ el sonido por defecto
  es prácticamente idéntico al anterior (solo atenuación leve cerca de Nyquist).
- **FR-110**: GUI: franja FILTER entre ENVELOPE y el pad con selector LP/BP/HP, perillas y curva de respuesta.
- **FR-111**: CLI `render`: `--filter`, `--cutoff`, `--resonance`, `--filter-env-amount`, `--key-track`.

## Fuera de alcance

Filtros de 24 dB/oct, autooscilación, drive ajustable, modulación por velocity o LFO (specs futuras).

## Criterios de éxito

- **SC-101**: Tests de respuesta en frecuencia del SVF (LP/BP/HP) dentro de ±1 dB del prototipo analógico
  por debajo de fs/8.
- **SC-102**: Propiedad: la salida del motor es finita y acotada para cualquier combinación de parámetros.
- **SC-103**: Carga DSP adicional < 1 % de un núcleo a 48 kHz.
