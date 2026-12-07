# Feature Specification: Automatización de perillas en Sinte Studio (011)

**Feature**: `011-studio-automation` · **Creada**: 2026-11-16 · **Estado**: implementada

**Entrada**: «Cuando muevo las perillas sin soltar el clic el sonido se modifica, pero no queda grabado
en la pista.» Decisiones del usuario: se graban **todas** las perillas (sonido de cada instrumento y
VOLUME/PAN de la pista), **solo con REC**, lo nuevo **reemplaza** lo anterior en su tramo y se puede
**borrar** la automatización de una pista. Amplía la spec 010, que dejaba la automatización fuera de
alcance.

## Escenarios de usuario y pruebas *(obligatorio)*

### Historia 1 - Grabar un barrido de perilla (Prioridad: P1)

**Dado** REC en marcha, **cuando** arrastro CUTOFF de una pista SINTE (o cualquier perilla de su panel,
o VOLUME/PAN en el mezclador), **entonces** al soltar queda grabado como automatización de esa pista y,
al volver a reproducir ese tramo, el sonido y la perilla repiten el movimiento.

1. Sin REC, mover perillas cambia el sonido pero no graba nada.
2. Un arrastre completo es un único paso de UNDO.
3. Grabar de nuevo sobre un tramo ya automatizado sustituye solo ese tramo.
4. Mientras arrastro una perilla automatizada, manda mi mano y no la automatización.
5. La automatización se guarda en el proyecto y suena igual en la exportación a WAV.

### Historia 2 - Ver y borrar (Prioridad: P2)

1. Cada carril dibuja la curva de cada parámetro automatizado de su pista.
2. **CLR AUTO** borra toda la automatización de la pista seleccionada (deshacible).

### Casos límite

- Antes del primer punto vale el primero y tras el último, el último (se mantiene).
- Proyectos sin automatización (spec 010) se abren igual.
- Parámetro que no existe en el tipo de pista, tick fuera de la canción o valor no numérico: proyecto
  rechazado. Valores fuera de rango: se saturan.
- Al arrancar el transporte, los valores automatizados entran sin suavizado; durante la reproducción se
  suavizan como cualquier cambio de perilla.

## Requisitos *(obligatorio)*

- **FR-1101**: Con el estudio grabando, cada perilla que se arrastra (sonido de cualquier pista, VOLUME y
  PAN) graba puntos `(posición, valor)` mientras dura el arrastre; al soltar, sustituyen el tramo que cubren.
- **FR-1102**: Al reproducir, cada parámetro automatizado toma el valor interpolado linealmente en la
  posición del cursor, con una resolución de 64 frames, salvo que el usuario lo esté arrastrando.
- **FR-1103**: La automatización forma parte del arreglo: UNDO/REDO, guardar/abrir y exportación.
- **FR-1104**: Límite de 131 072 puntos por proyecto.
- **FR-1105**: Los controles que no son perillas (selectores de forma de onda, botones) y los cambios con
  rueda o doble clic no se graban (solo arrastres).

## Criterios de éxito *(obligatorio)*

- **SC-1101**: Un barrido grabado se reproduce y se exporta con el mismo valor en cada bloque.
- **SC-1102**: Guardar y abrir conserva el 100 % de los puntos.
- **SC-1103**: Las pruebas de las specs 001–010 siguen en verde.

## Fuera de alcance

Editar puntos a mano, curvas no lineales, automatizar selectores y botones, automatizar el tempo.
