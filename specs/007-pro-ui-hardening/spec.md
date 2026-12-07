# Feature Specification: Interfaz profesional y endurecimiento (007)

**Estado**: implementada · **Fecha**: 2026-11-12

## Por qué

La GUI había crecido spec a spec (001 → 006) como franjas apiladas: dos estéticas distintas (panel
metálico claro arriba, franjas oscuras abajo), la barra de estado en mitad del panel, cuatro
implementaciones casi idénticas de «botones de elección», coordenadas sueltas en cada módulo y el
valor de cada control visible solo al pasar el ratón. Funcionaba, pero no era práctica ni seguía las
convenciones de los sintetizadores de software actuales.

A la vez, una auditoría del resto del código (rendimiento, buenas prácticas, seguridad) encontró el
núcleo en buen estado y tres puntos concretos que mejorar. Esta spec fija los estándares de la
interfaz y recoge esos tres puntos. **No cambia el sonido** ni el formato de presets.

## Historias de usuario

- **US1 — Leer el panel de un vistazo (P1).** Como músico quiero que los módulos sigan el flujo de
  señal y que cada control muestre siempre su valor, para saber qué suena sin tocar nada.
- **US2 — Controles coherentes (P1).** Como músico quiero que todas las perillas, selectores y
  botones se vean y se comporten igual en todos los módulos.
- **US3 — Ver el nivel de salida (P2).** Como músico quiero un medidor de nivel estéreo para saber
  si el sintetizador suena y cuánto margen queda antes del limitador.
- **US4 — Tocar con el ratón con más rango (P3).** Como músico quiero un teclado en pantalla de tres
  octavas que indique qué tecla del ordenador toca cada nota.

## Requisitos funcionales — interfaz

- **FR-601 Flujo de señal.** Fila 1: OSCILLATOR → FILTER → OUTPUT. Fila 2, bajo cada uno, su
  modulador: LFO, FILTER ENV, AMP ENV. Fila 3: DELAY → REVERB. Abajo, el teclado. Arriba, una
  cabecera con la marca, los presets y el estado (audio, MIDI, carga DSP, xruns).
- **FR-602 Una rejilla.** Toda posición sale de `layout.rs` (lienzo 960 × 668, margen 12,
  separación 8). Cada módulo deriva sus zonas (título, zona superior, fila de perillas) de su
  rectángulo. Ningún módulo usa coordenadas absolutas propias.
- **FR-603 Un juego de widgets.** `Knob` (arco de valor de 270°, bipolar desde el centro, etiqueta y
  valor siempre visibles), `Segmented` (toda elección entre opciones), `Button` (acciones y
  conmutadores), `frame::module` / `frame::display` (tarjetas y gráficos), `meter`. No se crean
  variantes por módulo.
- **FR-604 Una interacción.** Arrastre vertical; `Shift` = fino (×0,1); rueda; doble clic o
  `Ctrl`/`Cmd` + clic = valor por defecto. El cursor indica el arrastre vertical.
- **FR-605 Tamaño de las zonas interactivas.** Todo control tiene una zona interactiva de al menos
  24 × 24 unidades de diseño (WCAG 2.2, 2.5.8); las perillas, 44 × 44.
- **FR-606 Un tema y contraste verificado.** Todos los colores, tamaños de letra y radios son tokens
  de `theme.rs`. Texto sobre su fondo ≥ 4,5:1; acentos y estados sobre su fondo ≥ 3:1 (WCAG 2.1 AA,
  1.4.3 y 1.4.11). Un color de acento por familia de módulos (oscilador, filtro, amplificador, LFO,
  efectos).
- **FR-607 Repintado adaptativo.** En reposo la ventana se repinta a 5 Hz; mientras hay voces o el
  medidor sigue cayendo, a ≈ 30 Hz.
- **FR-608 Medidor de salida.** Pico estéreo tras el limitador, escala de −48 a 0 dB, subida
  instantánea y caída de 24 dB/s; verde, ámbar desde −6 dB y rojo desde −0,5 dB.
- **FR-609 Teclado en pantalla.** Tres octavas más el C final; las 15 notas del teclado del
  ordenador llevan su letra; las teclas que suenan (pulsadas o retenidas con HOLD) se iluminan.
- **FR-610 Textos externos.** Los nombres de dispositivo de audio y puerto MIDI se muestran sin
  caracteres de control y recortados a 44 caracteres.
- **FR-611 Accesibilidad.** Cada control publica su papel, nombre y valor (`WidgetInfo`) para los
  lectores de pantalla.

## Requisitos — rendimiento y seguridad

- **FR-620 Q del filtro en caché.** La Q solo se recalcula cuando cambia la resonancia suavizada
  (antes: un `powf` por muestra y por voz). La salida es idéntica bit a bit.
- **FR-621 Pico de salida RT-safe.** El callback acumula el pico por canal y lo publica en atómicos
  (`fetch_max` sobre los bits del `f32`): sin locks, sin reservas, sin caminos de panic.
- **FR-630 Lectura acotada de presets.** El tamaño se comprueba sobre el descriptor ya abierto y la
  lectura se limita a `MAX_PRESET_BYTES + 1`: no hay ventana entre comprobar y leer, y un archivo que
  crezca durante la lectura no puede agotar la memoria.
- **FR-631 Temporal exclusivo al guardar.** El archivo temporal se crea con `create_new`; si ya
  existe algo en esa ruta (restos o un enlace simbólico plantado) se elimina la entrada, sin
  seguirla, y se reintenta una vez. Nunca se escribe a través de un enlace.

## Criterios de éxito

- **SC-601** Todo parámetro (`ParamId::ALL`) tiene exactamente un control; ningún par de controles
  se solapa; todo control está dentro de su módulo. Lo comprueba un test, no una revisión visual.
- **SC-602** Los tests de contraste de FR-606 pasan para todos los tokens.
- **SC-603** `engine_render_512_poly8_filter` mejora ≥ 10 % respecto a la línea base (medido:
  232 µs → 195 µs, −16 %).
- **SC-604** `make fmt-check lint test` en verde; los renders offline no cambian.

## Fuera de alcance

Velocidad de nota, automatización, cambio de dispositivo desde la GUI, temas alternativos,
redimensionado no proporcional, y cualquier cambio en el DSP audible o en el formato de presets.
