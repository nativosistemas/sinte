# Feature Specification: LFO (vibrato, trémolo y barridos del filtro)

**Feature**: `004-lfo` · **Estado**: implementado · **Fecha**: 2026-11-10

## Contexto

Con oscilador, filtro y polifonía el sonido es estático mientras se mantiene una nota. Un LFO
(oscilador de baja frecuencia) le da movimiento: vibrato (pitch), trémolo (volumen) y barridos o
"wobble" del filtro.

## Historias de usuario

- **US1 (P1)**: Como músico quiero vibrato con profundidad y velocidad ajustables.
  *Aceptación*: con VIBRATO 50 ct y RATE 5 Hz, la frecuencia de un A4 oscila ±50 cents a 5 Hz.
- **US2 (P1)**: Quiero trémolo: el volumen baja periódicamente según TREMOLO (nunca sube por encima del nivel sin LFO).
- **US3 (P1)**: Quiero modular el corte del filtro (hasta ±4 octavas) para barridos lentos o wobble rítmico.
- **US4 (P2)**: Quiero elegir la forma del LFO: seno, triángulo, cuadrada, sierra descendente y S&H (aleatorio escalonado).
- **US5 (P3)**: Quiero ver la forma del LFO en el panel.

## Requisitos funcionales

- **FR-301**: Un LFO global (compartido por todas las voces), fase Q0.32. RATE 0,05–20 Hz, curva logarítmica, 5 Hz por defecto.
- **FR-302**: Formas SIN, TRI, SQR, SAW (descendente), S&H (valor aleatorio nuevo en cada ciclo, del `Noise` del motor). Salida en `[-1, 1]`.
- **FR-303**: La fase se reinicia cuando una nota empieza con el motor en silencio (inicio predecible); con notas sonando corre libre.
- **FR-304**: VIBRATO 0–200 cents (pico): `pitch += lfo · vibrato`.
- **FR-305**: TREMOLO 0–100 %: `ganancia ·= 1 − tremolo · (1 + lfo) / 2` (≤ 1 siempre).
- **FR-306**: LFO FILTER 0–100 % ↦ ±4 octavas sumadas al corte efectivo de cada voz.
- **FR-307**: Profundidades suavizadas; salida del LFO suavizada `LFO_OUTPUT_SMOOTHING_MS` (sin clics en SQR/S&H ni al cambiar de forma).
- **FR-308**: Por defecto todas las profundidades son 0 ⇒ el sonido es idéntico al anterior.
- **FR-309**: GUI: franja LFO con selector de forma, perillas RATE · VIBRATO · TREMOLO · FILTER y vista de la forma.
- **FR-310**: CLI `render`: `--lfo-wave`, `--lfo-rate`, `--vibrato`, `--tremolo`, `--lfo-filter`.

## Fuera de alcance

LFO por voz, sincronía con tempo, retardo/fade-in, segundo LFO, matriz de modulación.

## Criterios de éxito

- **SC-301**: Tests: frecuencia del LFO, rango de las formas, desviación del vibrato, profundidad del trémolo, barrido del filtro.
- **SC-302**: Propiedad: salida finita y acotada con cualquier combinación de parámetros.
- **SC-303**: 8 voces con vibrato y LFO al filtro < 5 % de un núcleo a 48 kHz.
