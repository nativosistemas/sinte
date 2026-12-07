# Prompt: caja de ritmos (spec 009)

Uso: en Claude Code, en la raíz del repositorio, ejecuta `/speckit-specify` y pega el bloque de abajo.
Después sigue el flujo normal: `/speckit-clarify` → `/speckit-plan` → `/speckit-tasks` →
`/speckit-analyze` → `/speckit-implement`.

---

```text
Feature 009: caja de ritmos sintetizada («Sinte Drums»).

CONTEXTO
Sinte ya suena bien y vive dentro del DAW, pero no tiene ritmo. Quiero una caja de ritmos de
síntesis pura (nada de samples): cada instrumento se genera con los mismos bloques DSP que ya
existen en sinte-core (oscilador, ruido, filtro SVF, envolventes, shaper), con un secuenciador
de pasos exacto a la muestra. Misma filosofía que Sinte: pocas cosas, bien hechas, comprobadas
por tests y con un panel coherente con el sistema de diseño actual.

Antes de escribir nada, lee .specify/memory/constitution.md (v1.2.0) y CLAUDE.md. Sus principios
son no negociables; esta spec no los enmienda. Si algo de lo que pido choca con ellos, dilo en
la spec como pregunta abierta en lugar de resolverlo por tu cuenta.

HISTORIAS DE USUARIO
- US1 (P1): Como músico quiero programar un patrón de 16 pasos con 8 instrumentos y oírlo en
  bucle a un tempo fijo. Aceptación: cada golpe cae en el frame exacto que corresponde a su
  paso y tempo, sin deriva tras 10 minutos de reproducción.
- US2 (P1): Quiero dar forma a cada instrumento (afinación, caída, tono, nivel, panorama) y que
  el cambio se oiga sin clics ni zipper noise.
- US3 (P1): Quiero acentos por paso y SWING global para que el patrón no suene mecánico.
- US4 (P1): Quiero renderizar offline un patrón a WAV de forma determinista
  (mismo patrón + mismos parámetros ⇒ mismos bytes).
- US5 (P2): Quiero guardar y cargar kits + patrones como presets JSON legibles, igual que los de
  Sinte (mismo directorio, mismos límites de tamaño y validación).
- US6 (P2): Quiero disparar los instrumentos por MIDI (mapa General MIDI de percusión) y desde
  el teclado del ordenador, además de con el secuenciador.
- US7 (P1): Dentro del DAW, quiero que el secuenciador siga el tempo y el transporte del
  anfitrión (play/stop/posición). Aceptación: con el DAW a 95 BPM, al darle a play en el compás 3
  la caja suena alineada con el compás 3; al parar el DAW, la caja para.
- US8 (P1): Quiero que la fuerza con la que toco un pad MIDI se oiga: suave suena suave,
  fuerte suena fuerte.

INSTRUMENTOS (8 pistas, todos sintetizados)
1. KICK: seno con envolvente de tono (barrido) y de amplitud; controles TUNE, DECAY, PUNCH (profundidad
   del barrido), DRIVE.
2. SNARE: dos parciales de tono + ruido filtrado; TUNE, DECAY, SNAPPY (mezcla tono/ruido), TONE.
3. CLAP: ráfagas de ruido BP repetidas + cola; DECAY, TONE, SPREAD.
4. CLOSED HAT y 5. OPEN HAT: ruido/metálico filtrado HP; TUNE, DECAY, TONE. El cerrado corta
   (choke) al abierto.
6. LOW TOM y 7. HIGH TOM: seno con barrido corto; TUNE, DECAY.
8. RIM SHOT: clic corto con un parcial de tono + ruido muy breve; TUNE, DECAY, TONE.
Comunes a cada pista: LEVEL, PAN, MUTE, SOLO. Cada pista es monofónica: un golpe nuevo
retoma la voz (con declick), no reserva otra.

SECUENCIADOR
- 1 patrón activo de 16 pasos × 8 pistas; cada paso: apagado / normal / acento.
- TEMPO 40–300 BPM, SWING 50–75 % (sobre semicorcheas pares), ACCENT (cantidad global).
- PLAY/STOP; al empezar, el paso 1 suena en el primer frame del bloque.
- Banco de capacidad fija (p. ej. 16 patrones) seleccionable; cambiar de patrón durante la
  reproducción ocurre al final del compás en curso.
- La edición de pasos desde la GUI llega al hilo de audio por la vía que ya fija el plan
  (atómicos / cola SPSC), nunca compartiendo memoria con locks.

INTERFAZ
- Panel en el mismo tema, rejilla y widgets de sinte-gui (Principio IX). Orden por flujo de
  señal: SEQUENCER (transporte, tempo, swing, patrón) → INSTRUMENTS (una columna por pista) →
  MIX (nivel, panorama, mute/solo) → OUTPUT (volumen y medidor).
- Rejilla de 16 × 8 pasos con indicador del paso en curso. Si hace falta un widget nuevo
  (botón de paso de tres estados) justifícalo frente a reutilizar el botón o el control
  segmentado existentes.
- Cada control muestra su valor con unidad; cumple el test de un control por parámetro, sin
  solapes y zona interactiva ≥ 24 × 24.

CLI
- `sinte-drums render --preset "<nombre>" --bars 4 salida.wav` y variantes con --tempo, --swing,
  --pattern. Límites de duración y de sample rate iguales a los de `sinte-osc render`.

FUERA DE ALCANCE
Samples/WAV de usuario, más de 16 pasos o compases de longitud variable, probabilidad/ratchets,
p-locks por paso, salidas individuales por pista en el plugin, efectos propios (si se quieren
delay/reverb, reutilizar los de spec 006 vía envío en una spec posterior), sincronía MIDI clock
externa en la app suelta.

CRITERIOS DE ÉXITO (medibles)
- SC-901: Test de temporización: en un render offline de 10 min a 48 kHz y 120 BPM, cada golpe
  cae en el frame calculado (error 0 frames), con y sin swing.
- SC-902: Proptest: salida finita y dentro de [-1, 1] tras el limitador para cualquier
  combinación válida de parámetros y patrones.
- SC-903: Render determinista: dos renders iguales producen el mismo SHA-256.
- SC-904: El proceso de audio no reserva, no bloquea, no registra logs ni puede entrar en panic
  (mismas pruebas que el motor actual); carga DSP con 8 pistas sonando < la del Sinte con 8 voces.
- SC-905: Ida y vuelta del preset JSON (kit + banco de patrones) sin pérdida; un JSON inválido se
  rechaza sin cambiar nada.
- SC-907: Test con anfitrión CLAP en proceso: a varios tempos (incluido un cambio de tempo a
  mitad) y arrancando en distintas posiciones, cada golpe cae en el frame que marca la posición
  del anfitrión; con el transporte parado no suena el secuenciador, pero las notas MIDI sí.
- SC-908: Test de velocidad: el pico de un golpe crece de forma monótona con la velocidad MIDI,
  y velocidad + acento nunca sacan la salida de [-1, 1].
- SC-906: Cobertura de líneas del DSP de percusión ≥ 85 %; `make fmt lint test` en verde y Sinte
  (app y plugin) no cambia de comportamiento.

DECISIONES YA TOMADAS (no volver a preguntarlas en /speckit-clarify)
- D1. Producto aparte: binario `sinte-drums` + plugin «Sinte Drums» en el mismo workspace, que
  reutiliza sinte-core, sinte-gui y sinte-preset. La app y el plugin Sinte actuales no cambian.
- D2. La pista 8 es RIM SHOT.
- D3. La velocidad MIDI (1–127) controla el nivel del golpe. El acento del secuenciador se suma
  a ella. Una velocidad 0 equivale a Note Off y se ignora.
- D4. La sincronía con el DAW entra en esta spec (US7 sube a P1): en el plugin, el tempo y el
  transporte (play/stop/posición) los marca el anfitrión. La app suelta usa su propio TEMPO.
```

---

## Por qué está escrito así

- **Qué y por qué, no cómo**: `/speckit-specify` produce `spec.md`; los tipos, hilos, colas y crates
  se fijan después en `plan.md` → "Decisiones de bajo nivel", como pide la constitución.
- **Principio I y II** aparecen como criterios medibles (SC-901, SC-904) en vez de como código.
- **Principio VIII (YAGNI)**: alcance cerrado y lista explícita de lo que queda fuera.
- **Principio IX**: el panel se describe por flujo de señal y cualquier widget nuevo se tiene que justificar.
- **Lo que ya has decidido** (D1–D4) va escrito para que `/speckit-clarify` no lo vuelva a
  preguntar y solo te consulte las dudas nuevas que encuentre.
