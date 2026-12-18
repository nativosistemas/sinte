# Contract: formatos de archivo (cambios)

## `sinte-voz-preset` v2

```json
{ "format": "sinte-voz-preset", "version": 2, "name": "Camila",
  "params": { "engine": "banco", "vibrato": 30, "...": 0 },
  "bank": { "path": "../bancos/Camila Melodia Act2", "scheme": "ja-vcv" } }
```

- `engine`: `"formantes"` | `"banco"` (por clave, como `vowel` y `dialect`).
- `bank` (opcional): `path` (relativa al archivo si queda debajo de su carpeta; si no, absoluta) y `scheme`
  opcional (`"es-vccv"` | `"ja-vcv"` | `"cv"`; ausente = detección automática).
- La v1 se lee igual que antes: `engine` = formantes, sin banco. Sinte escribe v2 solo si el preset tiene
  banco o `engine` = banco; si no, sigue escribiendo v1 (los archivos de la 022 no cambian).

## `sinte-voz-score` v2

Suma `"bank"` (mismo objeto que en el preset) y `"engine"`. El `bank` de la partitura reemplaza al del
preset. Sin estos campos, la partitura es v1 y suena como en la 022.

## Proyecto del estudio

Las pistas `"kind": "voz"` suman `"bank"` (mismo objeto). Exportar con un banco que no se encuentra canta
con formantes y lo avisa.

## Lista de grabación (`assets/voz/lista-es-vccv.txt`)

Una línea por archivo: `<nombre>.wav<TAB><lo que se canta>`; `#` comenta. Ejemplo:

```
_ka_ke_ki_ko_ku.wav	ka ke ki ko ku
_pra_pre_pri_pro_pru.wav	pra pre pri pro pru
_as_es_is_os_us.wav	as es is os us
```
