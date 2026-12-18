# Data Model: Sinte Voz con bancos de voz grabados (023)

Tipos nuevos y cambios. Identificadores en inglés; textos al usuario en español.

## `sinte-core` (sin E/S)

### `VoiceBank` (inmutable, `Arc`, se construye fuera del audio)

| Campo | Tipo | Notas |
|-------|------|-------|
| `name` | `BankName` (≤ 64 bytes UTF-8, `Copy`) | de `character.txt` o del nombre de la carpeta |
| `sample_rate` | `SampleRate` | la de salida (las muestras ya están convertidas) |
| `samples` | `Box<[f32]>` | todas las muestras mono, concatenadas |
| `fragments` | `Box<[Fragment]>` | ≤ `MAX_BANK_FRAGMENTS` |
| `marks` | `Box<[u32]>` | marcas de período de todos los fragmentos, concatenadas |
| `units` | `UnitTable` | tabla de unidades (R3) |
| `scheme` | `AliasScheme` | `EsVccv` \| `JaVcv` \| `Cv` |

### `Fragment` (`Copy`)

| Campo | Tipo | Notas |
|-------|------|-------|
| `start`, `len` | `u32` | en `samples`: desde `offset` hasta el corte |
| `fixed` | `u32` | frames de la zona fija (consonante) desde `start` |
| `preutterance` | `u32` | frames desde `start` hasta el comienzo de la vocal |
| `overlap` | `u32` | frames de fundido con el fragmento anterior |
| `marks` | `(u32, u32)` | rango en `marks` |
| `f0_hz` | `f32` | altura media grabada (para el aviso de rango y la elección multitono) |
| `pitch` | `u8` | índice del tono (bancos multitono, `prefix.map`), 0 si es monotono |

Invariantes (comprobadas al construir): `fixed ≤ len`, `preutterance ≤ len`, `overlap ≤ preutterance + fixed`,
marcas crecientes y dentro de `[start, start + len)`, todo finito.

### `UnitTable`

Índices `u32` a `fragments` (o `NONE = u32::MAX`), en arrays de tamaño fijo:

| Tabla | Índice | Tamaño |
|-------|--------|--------|
| `onset` | `prev (6: silencio, a, e, i, o, u) × cluster (MAX_ONSET_CLUSTERS) × vowel (5)` | `6 × 64 × 5` |
| `coda` | `vowel (5) × cluster (MAX_CODA_CLUSTERS)` | `5 × 16` |
| `ending` | `vowel (5)` | `5` |
| `vowel` | `prev (6) × vowel (5)` | `6 × 5` |

`cluster` es el índice de un grupo de fonemas en `ONSET_CLUSTERS` / `CODA_CLUSTERS` (tablas `const` del
español: «», «p», «pr», «pl», «b», «br», … ver [alias-maps](contracts/alias-maps.md)). Por tono, una
`UnitTable` por cada entrada de `prefix.map` (≤ `MAX_BANK_PITCHES`).

### `SyllableContext` (`Copy`, viaja en `VoiceFrame`)

| Campo | Tipo | Notas |
|-------|------|-------|
| `prev_vowel` | `Option<Vowel>` | vocal anterior (sílaba previa o melisma); `None` tras silencio |
| `onset` | `u8` | índice en `ONSET_CLUSTERS` |
| `vowel` | `Vowel` | núcleo (la primera vocal si hay sinalefa) |
| `coda` | `u8` | índice en `CODA_CLUSTERS` |
| `ends_phrase` | `bool` | sigue un silencio (se usa el fragmento de final) |

### Cambios en `VoiceFrame` (spec 022)

Se suman (el motor de formantes los ignora; los valores por defecto reproducen la 022):

| Campo | Tipo | Notas |
|-------|------|-------|
| `syllable` | `Option<SyllableContext>` | `None` = vocal suelta (sin letra) |
| `vowel_in` | `i64` | frames hasta el comienzo de la vocal de la sílaba (negativo: ya pasó) |
| `release_in` | `Option<u64>` | frames hasta el Note Off programado, si se conoce |
| `syllable_id` | `u32` | crece con cada sílaba nueva (para saber cuándo cambiar de fragmento) |

### `BankBackend: VoiceBackend`

Estado RT de tamaño fijo: dos «voces de fragmento» (`FragmentPlayer`: fragmento, posición de análisis,
próxima marca de síntesis, ganancia de fundido) para el fundido en `overlap`, la última sílaba vista y el
`Arc<VoiceBank>` actual. Recibe bancos por `BankLink` (cola `rtrb` de capacidad `BANK_SWAP_QUEUE`) y devuelve
el anterior por la cola de retiro.

### `DualBackend: VoiceBackend`

`FormantBackend` + `BankBackend` + `EngineChoice` (`Formant` \| `Bank`) + fundido de `ENGINE_CROSSFADE_MS`.
`Singer::new` (spec 022) no cambia y no tiene banco; `Singer::with_bank(sample_rate, shared, lyric_link,
bank_link)` crea el motor dual.

### Parámetro nuevo

| Clave | Nombre | Tipo | Opciones | Defecto |
|-------|--------|------|----------|---------|
| `engine` | ENGINE | elección | `formantes`, `banco` | `formantes` |

Índice 23 (el 24.º parámetro): no cambia los índices de la 022.

### Constantes nuevas (`sinte-core/src/constants.rs`)

| Constante | Valor |
|-----------|-------|
| `MAX_BANK_WAV_BYTES` | 512 MiB |
| `MAX_BANK_FRAGMENTS` | 20 000 |
| `MAX_BANK_PITCHES` | 8 |
| `MAX_OTO_LINE_BYTES` | 2 048 |
| `MAX_FRAGMENT_MS` | 30 000 |
| `MAX_ONSET_CLUSTERS` | 64 |
| `MAX_CODA_CLUSTERS` | 16 |
| `BANK_SWAP_QUEUE` | 2 |
| `BANK_RETIRE_QUEUE` | 4 |
| `ENGINE_CROSSFADE_MS` | 20 |
| `PSOLA_UNVOICED_HOP_MS` | 5 |
| `PSOLA_MIN_F0_HZ` / `PSOLA_MAX_F0_HZ` | 60 / 1 200 |

## `sinte-preset` (E/S y formatos)

### `BankSource` y carga

- `load_bank(dir: &Path, rate: SampleRate, scheme: Option<AliasScheme>) -> Result<LoadedBank, BankError>`
- `load_bank_zip(bytes: &[u8], rate, scheme)` (web).
- `LoadedBank { bank: VoiceBank, report: BankReport }`.

### `BankReport`

| Campo | Notas |
|-------|-------|
| `name`, `scheme`, `pitches` | |
| `fragments_ok`, `fragments_skipped` | |
| `covered`, `missing` | fonemas del español cubiertos y sin cubrir |
| `substitutions` | `(fonema, sustituto)` usados |
| `warnings` | `BankWarning` (máx. 100; el resto se cuenta) |
| `attribution` | texto de `character.txt` / `readme.txt` (≤ 4 KiB, sin controles) |

### `BankError` (rechazo) y `BankWarning` (aviso)

| Error | Mensaje |
|-------|---------|
| `NotFound` | «No se encontró el banco.» |
| `NoOto` | «La carpeta no tiene ningún oto.ini.» |
| `TooLarge` | «El banco pasa el límite de 512 MiB.» |
| `Empty` | «El banco no tiene ningún fragmento usable.» |
| `Zip` | «El archivo no es un .zip válido.» |

| Aviso | Mensaje |
|-------|---------|
| `BadLine { file, line }` | «Línea `<n>` de `<oto>`: no se entiende.» |
| `MissingWav { alias }` | «Falta el WAV de «`<alias>`».» |
| `OutsideFolder { file }` | «Se ignoró «`<archivo>`»: está fuera de la carpeta del banco.» |
| `BadWav { file }` | ««`<archivo>`» no es un WAV válido.» |
| `Duplicate { alias }` | «El alias «`<alias>`» está repetido; se usa el primero.» |
| `Undecodable { file }` | «`<archivo>` tiene caracteres que no se pudieron leer.» |
| `Substitution { phone, with }` | «El banco no tiene «`<fonema>`»: se canta con «`<sustituto>`».» |
| `OutOfRange { note }` | «La nota `<n>` está lejos del rango grabado: puede sonar artificial.» |

Los mensajes nunca muestran rutas absolutas: solo rutas relativas a la carpeta del banco.

### Cambios en formatos de archivo

- `sinte-voz-preset` v1 → v2: suma `"engine"` y `"bank"` (opcional). v1 se sigue leyendo (ENGINE =
  formantes, sin banco).
- `sinte-voz-score` v1 → v2: suma `"bank"` y `"scheme"` (opcionales).
- Proyecto del estudio: las pistas `voz` suman `"bank"` (opcional).

Detalle en [file-formats](contracts/file-formats.md).
