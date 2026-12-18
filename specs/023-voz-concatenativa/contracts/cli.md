# Contract: línea de comandos (cambios en `sinte-voz`)

## Opciones nuevas

| Comando | Opción | Efecto |
|---------|--------|--------|
| `play` | `--bank <CARPETA>` | carga el banco y pone ENGINE en banco |
| `render` | `--bank <CARPETA>` | reemplaza el banco de la partitura |
| `render`, `play` | `--engine formantes\|banco` | fuerza el motor |
| `render`, `play` | `--scheme es-vccv\|ja-vcv\|cv` | fuerza el mapa de alias |

## `sinte-voz banco`

```
sinte-voz banco info <CARPETA> [--scheme …]       # informe del banco
sinte-voz banco lista [--salida <ARCHIVO>]       # lista de grabación y guía
sinte-voz banco oto <CARPETA> [--force]          # genera oto.ini (y .frq) de grabaciones propias
```

- `info`: nombre, esquema detectado, tonos, fragmentos usados y descartados, fonemas cubiertos y sin cubrir,
  sustituciones y avisos (uno por línea, `aviso: …`), y la atribución.
- `lista`: imprime (o escribe) la lista de grabación y la guía: nota sugerida, tempo, formato del WAV
  (mono, 44,1 o 48 kHz, 16 o 24 bits).
- `oto`: no pisa `oto.ini` sin `--force`; informa archivos faltantes, silencios, saturación y alias que no
  ubicó.

## Códigos de salida

Los de la spec 022: 0 éxito, 1 error de ejecución (banco rechazado, E/S), 2 uso inválido (carpeta
inexistente, opción inválida). Un banco con avisos pero usable no es un error.
