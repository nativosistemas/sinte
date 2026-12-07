# Feature Specification: Presets (guardar y cargar sonidos)

**Feature**: `005-presets` · **Estado**: implementado · **Fecha**: 2026-11-12

## Contexto

Con ~30 parámetros, rehacer un sonido a mano es lento. Hace falta guardar el estado completo del panel
con un nombre, recuperarlo y partir de sonidos de fábrica.

## Historias de usuario

- **US1 (P1)**: Como músico quiero guardar el sonido actual con un nombre y cargarlo después.
- **US2 (P1)**: Quiero sonidos de fábrica para empezar (bajo, pad, lead, wobble…), de solo lectura.
- **US3 (P2)**: Quiero recorrer los presets con ◀ ▶ y ver si he modificado el cargado (`*`).
- **US4 (P2)**: Quiero renderizar un preset desde la CLI (`render --preset`) y listar los disponibles (`sinte presets`).
- **US5 (P3)**: Los presets de versiones anteriores deben seguir cargando cuando se añadan parámetros nuevos.

## Requisitos funcionales

- **FR-401**: Formato JSON legible: `{"format": "sinte-preset", "version": 1, "name": …, "params": {clave: número}}`.
  Las claves son estables (`ParamId::key`, snake_case) y nunca se renombran.
- **FR-402**: Al cargar: clave ausente ⇒ valor por defecto; clave desconocida o valor no numérico ⇒ se ignora con
  aviso; valor fuera de rango ⇒ se satura (`ParamSpec::sanitize`); `version` mayor que la soportada ⇒ error.
- **FR-403**: Presets de usuario en un directorio por plataforma (`$XDG_CONFIG_HOME/sinte/presets`,
  `~/.config/sinte/presets`, `%APPDATA%\sinte\presets`, `~/Library/Application Support/sinte/presets`),
  sobrescribible con `SINTE_PRESET_DIR`. Un archivo `<nombre>.json` por preset.
- **FR-404**: Nombres validados en la frontera: 1–48 caracteres, letras, dígitos, espacio y `- _ ( ) .`; sin separadores
  de ruta, sin empezar por `.` ni espacio, sin nombres reservados de Windows. Archivos > 64 KiB se rechazan; como
  máximo 1000 presets listados.
- **FR-405**: Guardado atómico (archivo temporal + `rename`): un fallo nunca deja un preset a medias.
- **FR-406**: Presets de fábrica embebidos en el binario (no se pueden sobrescribir; un preset de usuario con el
  mismo nombre se guarda aparte y se lista como de usuario).
- **FR-407**: GUI: barra PRESET arriba a la izquierda con ◀, desplegable, ▶ y SAVE (nombre editable; Enter guarda,
  Esc cancela); marca `*` si el sonido difiere del preset cargado; mensajes de estado breves. Mientras se escribe el
  nombre, el teclado no toca notas.
- **FR-408**: CLI: `sinte presets` lista fábrica y usuario; `render --preset <nombre|ruta.json>` (incompatible con las
  opciones de sonido explícitas).

## Fuera de alcance

Borrar/renombrar desde la GUI, bancos, categorías, importar presets de otros sintes.

## Criterios de éxito

- **SC-401**: Ida y vuelta JSON exacta para todos los parámetros; tests de compatibilidad (claves ausentes/desconocidas).
- **SC-402**: Tests de validación de nombres (traversal, reservados, longitud) y de tamaño máximo.
- **SC-403**: Todos los presets de fábrica renderizan audio finito, acotado y no silencioso.
