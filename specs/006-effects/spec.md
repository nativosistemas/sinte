# Feature Specification: Efectos (delay y reverb)

**Feature**: `006-effects` · **Estado**: implementado · **Fecha**: 2026-11-12

## Contexto

La salida del sinte es "seca": sin espacio ni repeticiones. Un delay y una reverb dan profundidad y son
imprescindibles para pads, leads y casi cualquier mezcla.

## Historias de usuario

- **US1 (P1)**: Como músico quiero un delay con tiempo, realimentación y mezcla para ecos.
  *Aceptación*: con TIME 250 ms y MIX > 0, una nota corta se repite cada 250 ms, cada vez más baja.
- **US2 (P1)**: Quiero una reverb con tamaño, amortiguación y mezcla para dar espacio.
- **US3 (P1)**: Las colas de delay y reverb siguen sonando al soltar las notas.
- **US4 (P2)**: Con MIX a 0 los efectos no cambian el sonido ni gastan CPU.
- **US5 (P2)**: Los presets guardan los efectos; los antiguos cargan con los efectos apagados.

## Requisitos funcionales

- **FR-501**: Cadena: `Σ voces · volumen · pan → DELAY → REVERB → limitador → saneado`.
- **FR-502**: DELAY estéreo: TIME 10–2000 ms (log, 375 ms por defecto), FEEDBACK 0–90 % (35 %), MIX 0–100 % (0).
  Paso bajo de un polo en la realimentación (`DELAY_DAMP_HZ`): cada repetición es más oscura. El tiempo se suaviza
  (60 ms) con lectura interpolada: moverlo produce un desliz de tono tipo cinta, sin clics.
- **FR-503**: REVERB estéreo tipo Freeverb (8 combs con amortiguación + 4 allpass por canal, afinaciones escaladas a la
  frecuencia de muestreo): SIZE 0–100 % (50 %), DAMP 0–100 % (50 %), MIX 0–100 % (0).
- **FR-504**: Mezcla tipo envío/retorno: `salida = seco + MIX · húmedo` (el seco nunca se atenúa).
- **FR-505**: Con MIX a 0 la entrada del efecto se corta y, cuando su cola baja de −120 dB, deja de procesarse
  (bypass exacto: salida idéntica bit a bit a la versión sin efectos).
- **FR-506**: Búferes dimensionados en `Engine::new` según la frecuencia de muestreo (nunca en el callback).
- **FR-507**: GUI: franja FX con grupos DELAY (TIME, FEEDBACK, MIX) y REVERB (SIZE, DAMP, MIX).
- **FR-508**: Presets: 6 claves nuevas; presets de fábrica con efectos donde suenan mejor.
- **FR-509**: CLI `render`: `--delay-time`, `--delay-feedback`, `--delay-mix`, `--reverb-size`, `--reverb-damp`, `--reverb-mix`
  y `--tail <s>` (0–30 s extra tras soltar la nota, para que las colas entren en el archivo).

## Fuera de alcance

Sincronía con tempo, ping-pong, chorus, distorsión, EQ, pre-delay, efectos por voz.

## Criterios de éxito

- **SC-501**: Tests: posición y decaimiento de los ecos, estabilidad con realimentación máxima, cola de reverb
  decreciente, bypass bit a bit con MIX 0, colas tras el Note Off.
- **SC-502**: Propiedad: salida finita y acotada con cualquier combinación de parámetros.
- **SC-503**: 8 voces + delay + reverb < 6 % de un núcleo a 48 kHz.
