# Research: Sinte Voz con bancos de voz grabados (023)

Cada decisión resuelve una pregunta abierta del plan. Formato: decisión, motivo, alternativas.

## R1 — Formato de banco: el de UTAU, tal cual

**Decisión**: leer la carpeta de un banco de UTAU sin convertirla: `oto.ini` en la raíz y en cada
subcarpeta, WAV PCM (8, 16, 24 o 32 bits enteros o 32 bits flotantes, mono o estéreo), `prefix.map`,
`character.txt` y `readme.txt`. Los `.frq` (curva de altura que genera UTAU) se usan si están; si no, la
altura se analiza al cargar (R5).

Cada línea de `oto.ini`: `archivo.wav=alias,offset,consonante,corte,preutterance,overlap`, en ms
(contrato [oto-format](contracts/oto-format.md)):

- `offset`: inicio del fragmento dentro del WAV.
- `consonante`: largo de la zona fija desde `offset` (no se estira).
- `corte`: si es negativo, largo del fragmento desde `offset`; si es positivo, lo que se descarta al final
  del WAV; 0 = hasta el final.
- `preutterance`: cuánto antes del comienzo de la nota empieza el fragmento (la nota empieza en la vocal).
- `overlap`: cuánto se funde con el fragmento anterior.

**Motivo**: es lo que entienden UTAU, OpenUtau y todos los bancos publicados (MARIAN DIVINO, Camila
Melodía). Un formato propio obligaría a convertir y a mantener un conversor.

**Alternativas**: formato propio (JSON con WAV) → descartado. Bancos de DiffSinger/ENUNU → son modelos
neuronales, fuera de alcance.

## R2 — Codificación de texto: `encoding_rs`

**Decisión**: nueva dependencia `encoding_rs` en `sinte-preset` (no en `sinte-core`) para leer `oto.ini`
y `prefix.map` en UTF-8 (con o sin BOM) o Shift-JIS, y `readme.txt`/`character.txt` también en UTF-16
(con BOM). Orden: BOM → UTF-8 válido → Shift-JIS. Los caracteres que no se pueden decodificar cuentan como
aviso.

**Motivo**: Camila Melodía tiene el `oto.ini` en Shift-JIS (alias en kana) y el `readme.txt` en UTF-16 LE;
es lo habitual en UTAU. `encoding_rs` es la biblioteca de codificaciones de Firefox: sin `unsafe` en la API,
MIT/Apache, mantenida, sin dependencias de sistema; `cargo deny` la acepta. Escribir una tabla Shift-JIS
propia (≈ 7000 caracteres) sería código grande y sin pruebas de terceros.

**Alternativas**: solo UTF-8 → los alias en kana de Camila serían ilegibles. `encoding` (crate viejo) →
sin mantenimiento.

## R3 — Selección de fragmentos: tabla de unidades precalculada al cargar

**Decisión**: el banco se traduce **al cargar** (fuera del audio) a una **tabla de unidades** indexada por
contexto español:

- **Ataque**: `(vocal previa | silencio, grupo de ataque, vocal)` → fragmento. Grupo de ataque: ninguno, una
  consonante o un grupo de dos (`pr`, `tr`, `bl`…), con los fonemas de la spec 022 ya realizados por
  dialecto.
- **Coda**: `(vocal, grupo de coda)` → fragmento VC (`a s`, `a n`).
- **Final**: `(vocal)` → fragmento de fin (`a-`, `a R`).
- **Vocal sola**: `(vocal previa | silencio, vocal)` → `a e`, `- a`.

La traducción la hace un **mapa de alias** por esquema (R4) que prueba candidatos en orden, como el
fonetizador de OpenUtau, y guarda el primero que existe; si ninguno existe, guarda un sustituto (R4) y un
aviso. En el audio, elegir un fragmento es leer un índice de una tabla de tamaño fijo: sin búsquedas de
texto ni reservas.

El articulador de la spec 022 ya conoce, al planear cada sílaba, la vocal previa, el grupo de ataque, la
vocal, la coda y los tiempos absolutos. El `VoiceFrame` suma un **contexto de sílaba** y la distancia en
frames al comienzo de la vocal y al final de la nota (data-model): con eso el motor de banco ubica el
fragmento como UTAU (el `preutterance` termina justo en el comienzo de la vocal) sin otra comunicación con
el articulador. El motor de formantes ignora esos campos.

**Motivo**: mantiene el contrato `VoiceBackend` (un motor por detrás de la misma articulación), cumple el
Principio I y reutiliza el silabeo, el G2P y los tiempos de la 022, que ya están probados.

**Alternativas**: que el motor reciba la letra y elija fragmentos por su cuenta → duplica la articulación.
Buscar alias por texto en el audio → reservas y tiempos variables.

## R4 — Mapas de alias

**Decisión**: tres mapas incluidos, elegidos solos por los alias que tiene el banco (o forzados en el
preset):

| Mapa | Para | Candidatos de ataque (en orden) | Coda | Final |
|------|------|---------------------------------|------|-------|
| `es-vccv` | MARIAN DIVINO y bancos «ES VCCV» de OpenUtau | `-CCV`, `CCV`, `_CV`, `-CV`, `CV` | `V CC`, `V C`, `VC` | `V-`, `V R` |
| `ja-vcv` | Camila y bancos japoneses VCV con extras | `V CV`, `- CV`, `CV`, `CV2` (extras `sp/`), kana de `CV` | `V C` | `V R`, `V -` |
| `cv` | bancos CV simples | `CV`, `- CV`, kana de `CV` | — | — |

Los símbolos de cada mapa siguen al del esquema: `es-vccv` usa los de OpenUtau (`jj` = «ll», `nJ` = «ñ»,
`rr`, `x` = «j», `B D G` = /β ð ɣ/); `ja-vcv` usa romaji (`ka`, `sha`, `cha`, `ja`, `nya`) y kana como
respaldo, más los extras en español de `sp/` (`rra`, `nia`, `tra2`, `lla`).

**Sustitutos** cuando falta un fonema (tabla completa en [alias-maps](contracts/alias-maps.md)):
/l/ → `r` japonesa en ataque (en coda, `V l` existe en Camila); /x/ → `h`; /θ/ (no se usa en
rioplatense) → `s`; /ʒ/ → `y`/`ll`; /β ð ɣ/ → `b d g`; /ɲ/ → `ny`/`ni`; grupo sin fragmento propio →
consonante sola + `_CV`/`CV`. Cada sustitución usada se informa una vez por banco.

**Motivo**: los dos bancos reales disponibles usan esquemas distintos; los mapas son datos (tablas
`const`), fáciles de probar con la tabla de palabras de la spec 022.

## R5 — Cambio de altura y de duración: TD-PSOLA con marcas al cargar

**Decisión**: **TD-PSOLA** (superposición y suma de granos sincronizados con el período). Al cargar el
banco (fuera del audio):

1. Curva de altura de cada fragmento: del `.frq` si existe (formato `FREQ0003`, una f0 cada 256 muestras),
   si no por **YIN** sobre el WAV.
2. **Marcas de período** (un instante por período glótico, en el pico de energía de cada ciclo) en las
   zonas sonoras; en las sordas, marcas fijas cada 5 ms.

En el audio, para cada fragmento que suena: el tiempo de síntesis avanza a la altura pedida (f0 de la
nota con vibrato y portamento); cada marca de síntesis toma el grano (dos períodos, ventana de Hann) de la
marca de análisis que corresponde según el **mapa de tiempo**: la zona fija (`consonante`) a velocidad 1; el
resto, estirada o comprimida para llenar la nota (repitiendo o saltando granos de la parte estable). Los
fragmentos se funden en el `overlap` con fundido de potencia constante.

**Motivo**: conserva los formantes (el timbre) al cambiar la altura, que es lo que pide FR-2304; es lo que
hacen los resamplers clásicos de UTAU con buena calidad en rangos de ±1 octava; cuesta pocas operaciones por
muestra (una suma de dos granos) y no reserva: los granos se leen del WAV ya cargado. Las marcas se calculan
una vez por banco.

**Alternativas**:
- **Remuestreo simple** (cambiar la velocidad): cambia los formantes («voz de ardilla») → descartado.
- **WORLD** (vocoder de análisis y síntesis, el de OpenUtau/«WORLDLINE»): más natural en rangos grandes,
  pero es un análisis espectral pesado; se puede sumar como otro motor después.
- **Phase vocoder**: borronea los transitorios de las consonantes.

## R6 — Memoria y carga

**Decisión**: muestras del banco en `f32` mono a la frecuencia de salida (convertidas al cargar con un
remuestreador de calidad, el mismo de Sinte Sampler), en un `Arc<VoiceBank>` inmutable que llega al motor por
una cola `rtrb` y vuelve por la cola de retiro (el patrón del `SampleSwap` de la spec 014). Límites (en
`constants.rs`): 512 MiB de WAV leídos por banco, 64 MiB por archivo (`MAX_SAMPLE_FILE_BYTES`), 20 000
alias, 2 048 caracteres por línea de `oto.ini`, 30 s por fragmento. La carga lee archivo por archivo,
corta en cuanto se pasa un límite y no sigue enlaces fuera de la carpeta.

Medida con Camila Melodía (99 MB de WAV a 44,1 kHz, 16 bits, mono): ≈ 49 M muestras → ≈ 196 MB en `f32` a
44,1 kHz, ≈ 213 MB a 48 kHz. Se carga solo lo que referencian los `oto.ini` (los WAV de `en/` se cargan
igual si el banco los nombra: no se filtra por idioma).

**Motivo**: mismo modelo que el sampler (probado, RT-safe); simplicidad sobre streaming desde disco.

**Alternativas**: leer del disco en el audio → prohibido (Principio I). Cargar solo los alias que usa la
tabla de unidades → menos memoria; se deja como mejora si hace falta (YAGNI).

## R7 — Motor dual y parámetro ENGINE

**Decisión**: `Singer` tiene los dos motores (`FormantBackend` y `BankBackend`) detrás de un
`DualBackend: VoiceBackend`. ENGINE (`formantes` | `banco`, 24.º parámetro, clave `engine`) elige; al cambiar
de motor o de banco se funden 20 ms. Sin banco cargado, `banco` canta con formantes. Las ejecuciones sin
banco son idénticas bit a bit a las de la 022 (el motor de banco no consume ruido ni estado).

**Motivo**: un solo instrumento, un solo panel, las mismas partituras; compatibilidad SC-2308.

## R8 — Referencias a bancos en archivos

**Decisión**: presets, partituras y proyectos guardan `"bank": { "path", "scheme"? }` (escritorio) o el
nombre del banco en la carpeta de trabajo (MCP: `voz/bancos/<nombre>/`). Ruta relativa al archivo si está debajo de él;
absoluta si no. Nunca se guardan audios. Un banco que no se encuentra deja el motor en formantes con un aviso.

## R9 — Banco propio: lista de grabación y `oto.ini` automático

**Decisión**: lista de grabación propia `assets/voz/lista-es-vccv.txt` (licencia del repositorio), con
cadenas cantadas en una nota del estilo `_ka_ke_ki_ko_ku` (consonante seguida de vocales, a 120 BPM), que
cubren los ataques, los grupos y las codas del español con ≈ 160 archivos. `sinte-voz banco oto
<carpeta>` genera el `oto.ini`:

1. Energía y f0 (YIN) por tramos de 5 ms.
2. Cada sílaba de la cadena se ubica por el patrón esperado de la lista (se sabe qué se cantó y a qué
   tempo): comienzo de vocal = subida de periodicidad; consonante = tramo previo no periódico o de baja
   energía.
3. `offset` = comienzo de la consonante − 10 ms; `preutterance` = comienzo de la vocal − `offset`;
   `consonante` = preutterance + 40 ms; `overlap` = preutterance / 3; `corte` = comienzo de la sílaba
   siguiente.

Nunca pisa un `oto.ini` existente sin `--force`. Informa archivos faltantes, silencios, saturación y alias
que no pudo ubicar.

**Motivo**: SC-2307 (≥ 90 % de alias usables sin tocar). La lista es nuestra: no hay licencias de terceros.

## R10 — Web: banco desde `.zip`

**Decisión**: en `sinte-web`, el usuario elige un `.zip`; se lee en memoria con la crate `zip` (sin
`default-features`, con `deflate` en Rust puro), solo para `wasm32`. Mismos límites que en escritorio,
comprobados con los tamaños declarados antes de descomprimir. Se guarda solo durante la sesión.

**Motivo**: el navegador no da carpetas de forma portable; un `.zip` es como se distribuyen los bancos.

## R11 — Pruebas sin bancos de terceros

**Decisión**: un **banco sintético** generado por un test de `sinte-preset` con el motor de formantes de la
022 (un `oto.ini` ES VCCV mínimo y sus WAV, en un directorio temporal). Sirve para probar lectura, mapas,
tabla de unidades, PSOLA (afinación ±10 cents, duración), determinismo y bloques. Los bancos reales
(MARIAN, Camila) solo se usan en la prueba de escucha manual, desde una carpeta del autor.

**Motivo**: FR-2314; los bancos de terceros no se pueden incluir ni modificar.

## R12 — Rendimiento

**Decisión**: presupuesto de 15 % de un núcleo para una voz con efectos (SC-2305), medido con un benchmark
`singer_bank` sobre el banco sintético. TD-PSOLA suma como mucho 2 granos solapados por fragmento y 2
fragmentos en fundido: ≈ 4 lecturas con ventana por muestra.
