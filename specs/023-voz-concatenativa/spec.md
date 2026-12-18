# Feature Specification: Sinte Voz con bancos de voz grabados (023)

**Feature**: `023-voz-concatenativa` · **Creada**: 2026-12-17 · **Estado**: borrador

**Entrada**: descripción del usuario: «Segundo motor de Sinte Voz, concatenativo, que use bancos de voz
grabados en el formato de UTAU/OpenUtau. Las dos cosas: probar con un banco existente de licencia libre
si aparece, y después grabar mi propia voz y usarla igual.»

## Contexto

La spec 022 creó Sinte Voz con un motor de **síntesis de formantes**: las vocales se reconocen (5 de 5),
pero las palabras no alcanzaron el objetivo. En la mejor de tres rondas de escucha el autor entendió 13 de
30 palabras (43 %), y la meta era el 70 % (SC-2204 de la spec 022). Las fricativas y las oclusivas sordas
salen bien; las nasales, /l/ y las consonantes suaves /β ð ɣ/ no, y los ajustes ya dan mejoras pequeñas
(ver `specs/022-sinte-voz/escucha/resultados.md`).

Esta spec agrega un **segundo motor**, como el que usan UTAU y OpenUtau: en vez de calcular la voz, une
fragmentos de **voz grabada** (un «banco de voz») y les cambia la altura y la duración para seguir la
melodía. Las consonantes son las de una persona real, así que se entienden sin modelos acústicos.

El motor nuevo entra por el mismo lugar que el de formantes (el contrato `VoiceBackend` de la spec 022).
Todo lo que ya existe sigue igual: la letra, el silabeo, los fonemas, los tiempos, el panel, el estudio, las
partituras, la web y las herramientas MCP. Solo se suma un parámetro **ENGINE** (formantes o banco) y la
elección del banco.

Los bancos se leen en el **formato estándar de UTAU** (una carpeta con archivos WAV y un `oto.ini` que dice
dónde empieza y termina cada fragmento). Así Sinte usa cualquier banco existente y también el que grabe
el autor.

### Licencias

Sinte se publica con licencia `MIT OR Apache-2.0`. Los bancos de terceros tienen sus propias condiciones:

- **MARIAN DIVINO** (Kanabun, español, VCCV) es el mejor candidato encontrado: permite modificar los audios y
  el `oto.ini`, usarlo con cualquier sintetizador, redistribuirlo y usarlo comercialmente, siempre con
  atribución. Pero restringe ciertos contenidos y el autor puede pedir que se retire contenido publicado.
  Esas condiciones no son compatibles con la licencia de Sinte, así que **no se incluye en el
  repositorio**: Sinte lo carga desde una carpeta del usuario, que lo descarga del sitio del autor.
- **Camila Melodía** (GaTan / Yesi-chan, Act2.4; japonés, inglés y español; 44,1 kHz, 16 bits, mono,
  unos 99 MB): raíz CV en kana, carpeta `vcv/` (1396 alias, con codas en letras latinas como «a s», «a l»,
  «a n») y carpeta `sp/` con extras del español (rr, ñ como «nia», grupos «bra», «tra»). Su `readme.txt`
  dice «For non-comercial use only». Se puede distribuir gratis, pero
  prohíbe el uso comercial y modificar las grabaciones (el `oto.ini` solo se puede editar para mejorar la
  calidad). Tampoco se incluye en el repositorio, ni se usa para generar archivos de prueba: sirve como
  segundo banco de prueba, cargado desde una carpeta del usuario, para uso no comercial.
- El **banco del autor de Sinte** podrá incluirse en el repositorio si él lo publica con una licencia
  compatible (por ejemplo, CC BY 4.0 o la misma de Sinte).

Ningún banco viaja dentro de los binarios en esta spec: sin banco elegido, Sinte Voz canta con formantes,
como hoy.

## Clarifications

### Session 2026-12-17

- Q: ¿De dónde sale la voz grabada? → A: Las dos cosas: un banco existente de licencia libre para probar,
  si aparece, y después la voz del autor, grabada con una lista en español y un `oto.ini` generado
  automáticamente. Sinte lee el formato estándar de UTAU para que los dos funcionen igual.
- Q: ¿Se incluye MARIAN DIVINO en el repositorio? → A: No (condiciones de uso incompatibles con
  `MIT OR Apache-2.0`); se carga desde una carpeta del usuario.
- Q: ¿Y Camila Melodía (Act2.4), que encontró el autor? → A: Tampoco se incluye (uso no comercial y sin
  modificar las grabaciones); se usa como segundo banco de prueba desde una carpeta del usuario. Si su
  esquema de alias no es VCCV ni CV (la página la describe como VCV), se agrega VCV a FR-2303.

## Escenarios de usuario y pruebas *(obligatorio)*

### Historia 1 - Cantar una partitura con un banco de voz (Prioridad: P1)

Como músico, quiero renderizar una partitura con letra usando un banco de voz grabado que tengo en una
carpeta, para que las palabras se entiendan.

**Por qué esta prioridad**: es el objetivo de la spec. Con esto solo ya se puede repetir la prueba de
escucha y comprobar si se llega al 70 %.

**Prueba independiente**: con una partitura de la spec 022 y la carpeta de un banco, `sinte-voz render`
produce un WAV que canta la letra con la voz del banco, en la melodía de la partitura.

**Escenarios de aceptación**:

1. **Dado** un banco válido en una carpeta, **cuando** renderizo una partitura indicando esa carpeta,
   **entonces** el WAV canta la letra con la voz grabada, afinada a cada nota (±10 cents) y con la duración
   de cada nota.
2. **Dado** el mismo banco, partitura y frecuencia de muestreo, **cuando** renderizo dos veces, **entonces**
   los dos WAV son idénticos.
3. **Dado** un banco al que le faltan fragmentos que la letra necesita, **cuando** renderizo, **entonces**
   se canta igual con el fragmento más parecido disponible y se avisa qué faltó.
4. **Dada** una partitura sin banco indicado, **cuando** la renderizo, **entonces** el resultado es
   idéntico al de la spec 022 (motor de formantes).

---

### Historia 2 - Elegir el motor y el banco en el programa (Prioridad: P1)

Como músico, quiero elegir en el panel de Sinte Voz entre la voz de formantes y un banco grabado, y tocar en
vivo con la letra como hasta ahora.

**Por qué esta prioridad**: sin esto el banco solo sirve desde la línea de comandos.

**Prueba independiente**: abrir Sinte Voz, elegir la carpeta de un banco, poner ENGINE en «banco» y tocar:
cada nota canta la sílaba siguiente con la voz grabada.

**Escenarios de aceptación**:

1. **Dado** el panel abierto, **cuando** elijo la carpeta de un banco, **entonces** se carga sin cortar el
   audio y el panel muestra su nombre, la cantidad de fragmentos y los avisos.
2. **Dado** un banco cargado, **cuando** cambio ENGINE entre formantes y banco, **entonces** la voz cambia
   sin clics y las notas que suenan terminan bien.
3. **Dado** un preset guardado con ENGINE en banco, **cuando** lo vuelvo a abrir, **entonces** recuerda el
   motor y la carpeta del banco; si la carpeta ya no existe, canta con formantes y lo avisa.
4. **Dada** una pista VOZ en Sinte Studio, **cuando** le pongo un banco, **entonces** la pista lo usa al
   tocar, al reproducir y al exportar, y el proyecto lo guarda.

---

### Historia 3 - Grabar mi propio banco (Prioridad: P2)

Como autor, quiero grabar mi voz siguiendo una lista en español y obtener un banco que Sinte pueda usar, sin
marcar a mano cada fragmento.

**Por qué esta prioridad**: da una voz propia, sin restricciones de licencia, que puede venir con Sinte.

**Prueba independiente**: con la lista de grabación de Sinte, grabar los WAV en cualquier programa, pasar la
carpeta a `sinte-voz banco` y obtener un `oto.ini` con el que la Historia 1 funciona.

**Escenarios de aceptación**:

1. **Dado** que quiero grabar, **cuando** pido la lista de grabación, **entonces** Sinte me da la lista de
   palabras o sílabas a cantar en español, con el nombre de archivo de cada una y una guía (nota, tempo,
   cómo grabar).
2. **Dada** una carpeta con mis grabaciones, **cuando** pido generar el banco, **entonces** Sinte genera
   el `oto.ini` sin intervención y avisa qué archivos faltan, cuáles están en silencio y cuáles parecen
   mal grabados (saturados, demasiado cortos).
3. **Dado** el banco generado, **cuando** reviso su informe, **entonces** veo qué fonemas del español
   cubre y cuáles no.

---

### Historia 4 - Banco en el navegador (Prioridad: P3)

Como usuario de la versión web, quiero cargar un banco (en un archivo comprimido) y cantar con él, igual que
cargo un WAV en Sinte Sampler.

**Prueba independiente**: abrir Sinte Voz en el navegador, cargar el `.zip` de un banco y tocar.

**Escenarios de aceptación**:

1. **Dado** el `.zip` de un banco, **cuando** lo cargo en la página, **entonces** canta con él; el banco no
   sale del equipo y solo dura mientras la página está abierta.

---

### Historia 5 - Bancos desde Claude (MCP) (Prioridad: P3)

Como usuario de Claude, quiero que las herramientas de voz puedan cantar con un banco que está en mi
carpeta de trabajo.

**Escenarios de aceptación**:

1. **Dado** un banco en la subcarpeta de bancos de la carpeta de trabajo, **cuando** pido renderizar una
   partitura con ese banco, **entonces** el WAV usa la voz grabada; las herramientas nunca escriben ni
   borran dentro del banco.

---

### Edge Cases

- **Banco malformado**: `oto.ini` con líneas rotas, valores fuera de rango, alias repetidos, WAV inexistentes,
  rutas que intentan salir de la carpeta (`../`), WAV que no son WAV: se ignoran esas entradas con un aviso;
  si no queda ningún fragmento usable, el banco se rechaza con un mensaje claro. Nunca se cae el programa.
- **Codificación**: `oto.ini` en UTF-8 o en Shift-JIS (habitual en UTAU), `readme.txt` también en UTF-16;
  los caracteres que no se puedan leer se informan.
- **Varias carpetas y `oto.ini`** en un mismo banco (por idioma o esquema, como Camila: raíz CV en kana,
  `vcv/`, `sp/`, `en/`): se leen todas y, ante alias repetidos, gana el del esquema elegido.
- **Tamaño**: un banco más grande que el límite de memoria se rechaza antes de cargarse entero.
- **Frecuencias de muestreo distintas** entre los WAV del banco y la salida: se convierten al cargar.
- **Notas fuera del rango del banco** (muy agudas o graves): se cantan igual, con el aviso de que pueden
  sonar artificiales.
- **Notas muy cortas**: la consonante se comprime como en la spec 022; nunca se corta el audio.
- **Banco multitono** (carpetas o sufijos por altura): se elige el tono grabado más cercano a cada nota.
- **Cambiar de banco mientras suena**: el cambio ocurre fuera del hilo de audio y sin clics, como el cambio
  de sample en Sinte Sampler.
- **Dialecto**: el banco canta con la pronunciación con que fue grabado; si la letra pide un fonema que el
  banco no tiene (por ejemplo [ʒ] en un banco neutro), se usa el más parecido y se avisa.

## Requisitos *(obligatorio)*

### Requisitos funcionales

- **FR-2301**: El parámetro **ENGINE** elige el motor: `formantes` (predeterminado) o `banco`. Con `banco` y
  sin banco cargado, se canta con formantes.
- **FR-2302**: Sinte lee bancos en el formato de UTAU: una carpeta con WAV y un `oto.ini` por carpeta, con
  los campos por fragmento: archivo, alias, inicio, zona fija (consonante), fin, pre-ataque (preutterance) y
  solapamiento (overlap). También lee el `prefix.map` de los bancos multitono.
- **FR-2303**: Se admiten los esquemas **VCCV** (el de OpenUtau «ES VCCV»), **VCV** y **CV**, con alias en
  letras latinas o en kana japonés. Un **mapa de alias** por esquema traduce los fonemas de la spec 022 a los
  alias del banco; Sinte trae mapas para «ES VCCV» (MARIAN DIVINO) y para bancos japoneses VCV/CV con
  extras en español (Camila Melodía). Si falta un fonema, se usa el más parecido (por ejemplo /l/ → la «r»
  japonesa, /x/ → «h») y se avisa.
- **FR-2304**: El motor une los fragmentos con fundidos en las zonas de solapamiento y cambia su altura y su
  duración para seguir la melodía, el vibrato y el portamento de la spec 022, sin cambiar el timbre de la voz
  al subir o bajar de altura en el rango del banco.
- **FR-2305**: Los parámetros de expresión de la spec 022 que tienen sentido con voz grabada siguen
  funcionando con el banco: VIBRATO, VIB RATE, VIB DELAY, PORTAMENTO, VEL SENS, la envolvente, los efectos,
  VOLUME y PAN. Los que solo existen en el modelo de formantes (TENSION, BREATH, FORMANT, VOWEL) se ignoran
  con banco y el panel los muestra inactivos.
- **FR-2306**: La carga de un banco ocurre fuera del hilo de audio. El hilo de audio nunca espera a la carga
  ni reserva memoria para ella; el cambio de banco se aplica entre notas o con un fundido.
- **FR-2307**: Todo lo que viene de un banco se valida: rutas dentro de la carpeta del banco, límites de
  tamaño por archivo, por banco y de cantidad de fragmentos, valores numéricos finitos y en rango. Una entrada
  inválida se descarta con un aviso; un banco sin fragmentos usables se rechaza.
- **FR-2308**: Los presets de Sinte Voz, las partituras y los proyectos del estudio guardan el motor y la
  **referencia** al banco (la carpeta), no sus audios. Los archivos de la spec 022 sin estos campos siguen
  abriéndose y suenan igual.
- **FR-2309**: `sinte-voz render` y `sinte-voz play` aceptan la carpeta de un banco; `sinte-voz banco`
  muestra el informe de un banco (fragmentos, fonemas cubiertos, avisos).
- **FR-2310**: Sinte incluye una **lista de grabación** en español para el esquema VCCV, con la guía de
  grabación, y `sinte-voz banco` genera el `oto.ini` de una carpeta de grabaciones hechas con esa lista
  (detección de inicio, vocal estable y fin), sin pisar un `oto.ini` existente sin confirmación explícita.
- **FR-2311**: El panel de Sinte Voz y el de la pista VOZ del estudio permiten elegir el banco (diálogo de
  carpeta o arrastrar la carpeta), muestran su nombre, sus avisos y su atribución (el `character.txt` o
  `readme.txt` del banco, si existen).
- **FR-2312**: La versión web carga un banco desde un `.zip` elegido por el usuario, con los mismos límites,
  y lo guarda solo durante la sesión.
- **FR-2313**: Las herramientas MCP aceptan el nombre de un banco de la subcarpeta de bancos de la carpeta
  de trabajo; nunca escriben ni borran dentro de un banco.
- **FR-2314**: El repositorio no incluye bancos de terceros. Los tests usan un banco pequeño generado por
  Sinte (por ejemplo, con el motor de formantes) y licenciado como el resto del repositorio.
- **FR-2315**: Los eventos de log siguen la spec 022 y suman la carga de bancos (`bank_loaded`,
  `bank_rejected`) con cuentas y avisos, sin rutas absolutas del usuario.

### Key Entities

- **Banco de voz**: carpeta con grabaciones y su configuración; tiene nombre, esquema de alias (VCCV o CV),
  tonos grabados, fragmentos, atribución y avisos de carga.
- **Fragmento**: un trozo de una grabación con su alias (por ejemplo «ka» o «a k»), sus tiempos de inicio,
  zona fija, fin, pre-ataque y solapamiento, y el tono con que se grabó.
- **Referencia a banco**: lo que guardan presets, partituras y proyectos: la carpeta del banco (o su nombre
  en la carpeta de trabajo de MCP), nunca los audios.
- **Lista de grabación**: las entradas que hay que cantar para cubrir el español en el esquema VCCV, con el
  nombre de archivo de cada una.
- **Informe de banco**: fragmentos válidos, fonemas cubiertos y sin cubrir, y avisos.

## Criterios de éxito *(obligatorio)*

### Resultados medibles

- **SC-2301**: Inteligibilidad: en la prueba de escucha de la spec 022 (30 palabras nuevas cantadas en una
  nota, el autor como oyente, sin ver las respuestas), con un banco VCCV en español se reconoce al menos el
  **70 %** de las palabras, y al menos el 90 % de las vocales.
- **SC-2302**: Afinación: cada nota cantada con banco está a menos de 10 cents de su altura, en el rango del
  banco.
- **SC-2303**: Determinismo: misma partitura, banco y frecuencia de muestreo dan WAV idénticos, y el render
  en bloques de cualquier tamaño es igual al render de una vez.
- **SC-2304**: Robustez: ningún banco, por malformado que esté, hace caer el programa ni produce valores no
  finitos; se comprueba con bancos generados al azar (pruebas de propiedades).
- **SC-2305**: Tiempo real: una voz con banco y todos los efectos usa menos del 15 % de un núcleo a 48 kHz
  con bloques de 128 frames.
- **SC-2306**: Carga: un banco de 150 MB de WAV se carga en menos de 5 segundos en un equipo de escritorio
  actual, sin cortar el audio que está sonando.
- **SC-2307**: Banco propio: con la lista de grabación de Sinte, al menos el 90 % de los fragmentos
  generados automáticamente se usan sin corregirlos a mano.
- **SC-2308**: Compatibilidad: todos los presets, partituras y proyectos de la spec 022 renderizan
  exactamente igual que antes de esta spec.

## Supuestos

- El oyente de la prueba de escucha es el autor, como en la spec 022.
- El banco para la primera prueba es MARIAN DIVINO, que el autor descarga del sitio de Kanabun; no se
  distribuye con Sinte. Si su `oto.ini` no sigue el esquema «ES VCCV», se agrega un mapa de alias.
- Las grabaciones propias se hacen con un programa externo (Audacity u otro), no dentro de Sinte.
- Los bancos son monotono o multitono con `prefix.map`; las variantes expresivas («appends») quedan para más
  adelante.
- Los límites iniciales: 512 MiB de WAV por banco, 64 MiB por archivo, 20 000 fragmentos; se fijan en el plan.
- Un banco grabado en otro idioma se puede cargar, pero solo se garantiza la calidad con bancos en español.

## Fuera de alcance

- Síntesis neuronal (DiffSinger y similares).
- Grabar dentro de Sinte.
- Editar el `oto.ini` en una interfaz gráfica (se edita como texto).
- Incluir bancos de terceros en el repositorio o en los paquetes.
- Las «appends» y los bancos con varias expresiones por fonema.
