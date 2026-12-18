# Contract: lectura de bancos de UTAU

Lo que Sinte acepta de una carpeta de banco. Todo lo que no cumple se descarta con un aviso
([data-model](../data-model.md#bankerror-rechazo-y-bankwarning-aviso)); un banco sin fragmentos usables se
rechaza.

## Archivos

| Archivo | Dónde | Uso |
|---------|-------|-----|
| `oto.ini` | raíz y cualquier subcarpeta (hasta 2 niveles) | fragmentos |
| `*.wav` | junto a su `oto.ini` | audio |
| `*_wav.frq` | junto a su WAV | curva de altura (opcional) |
| `prefix.map` | raíz | tonos de bancos multitono (opcional) |
| `character.txt`, `readme.txt` | raíz | nombre y atribución (opcional) |

No se siguen enlaces simbólicos ni rutas fuera de la carpeta; un nombre de WAV con `..`, `/` al principio,
`\` o `:` se descarta (`OutsideFolder`).

## Codificación

BOM (UTF-8 / UTF-16 LE / UTF-16 BE) → UTF-8 válido → Shift-JIS. Fin de línea CRLF o LF. Líneas de más de
`MAX_OTO_LINE_BYTES` se descartan.

## Línea de `oto.ini`

```
<wav>=<alias>,<offset>,<consonante>,<corte>,<preutterance>,<overlap>
```

- Números en ms, decimales con punto; vacío = 0. Deben ser finitos.
- `alias` vacío ⇒ el nombre del WAV sin extensión.
- `offset ≥ 0`; `consonante ≥ 0`; `preutterance ≥ 0`; `overlap` puede ser negativo (se toma 0).
- `corte < 0` ⇒ largo = `−corte` desde `offset`; `corte > 0` ⇒ fin = largo del WAV − `corte`; `corte = 0` ⇒ fin
  del WAV.
- El fragmento resultante debe tener `0 < largo ≤ MAX_FRAGMENT_MS` y quedar dentro del WAV.
- Un mismo WAV puede tener varios alias (Camila: `jya.wav=jya` y `jya.wav=lla`).
- Alias repetido: gana el primero, salvo que esté en la carpeta del esquema elegido (R4).

## WAV

PCM entero de 8, 16, 24 o 32 bits o flotante de 32 bits; mono o estéreo (estéreo → promedio); 8 kHz a
192 kHz; ≤ `MAX_SAMPLE_FILE_BYTES`. Se convierte a `f32` mono a la frecuencia de salida al cargar.

## `.frq` (`FREQ0003`)

```
"FREQ0003" | hop: i32 | f0 media: f64 | 16 bytes en blanco | n: i32 | n × (f0: f64, amplitud: f64)
```

Little endian. Se acepta si `hop` está entre 32 y 4 096, `n` cubre el WAV (±1 tramo) y los valores son
finitos y no negativos; si no, se ignora y se analiza la altura con YIN.

## `prefix.map`

```
<nota>\t<prefijo>\t<sufijo>
```

Una línea por nota MIDI por nombre (`C4`, `A#3`). Cada combinación distinta de prefijo y sufijo es un tono
(≤ `MAX_BANK_PITCHES`); su altura es la media de las notas que la usan. Para cada nota se usa el tono de esa
nota.
