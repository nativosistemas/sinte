# Quickstart: validar Sinte Voz con bancos (023)

Requisitos: el workspace compilado (`cargo build --release -p sinte-app --bin sinte-voz`) y, para los pasos
con voz real, un banco en una carpeta propia, fuera del repositorio:

- **MARIAN DIVINO** (ES VCCV), de la página de Kanabun.
- **Camila Melodía Act2.4** (VCV japonés con extras en español), de la página de su autora. Solo uso no
  comercial.

## 1. Automáticos (sin bancos de terceros)

```bash
make fmt lint test        # incluye el banco sintético (R11): lectura, mapas, PSOLA, determinismo
cargo bench -p sinte-core --bench singer_bank   # < 15 % de un núcleo (SC-2305)
```

## 2. Informe de un banco

```bash
sinte-voz banco info ~/bancos/"Camila Melodia Act2"
```

Esperado: esquema `ja-vcv`, ≈ 1 900 fragmentos, sustituciones de /l/ en ataque (→ `r`) y /x/ (→ `h`), y la
atribución con «For non-comercial use only».

## 3. Cantar una partitura

```bash
sinte-voz render specs/022-sinte-voz/escucha/cielito.json cielito-camila.wav \
  --bank ~/bancos/"Camila Melodia Act2"
```

Esperado: canta «Ay, ay, ay, ay, canta y no llores» con la voz de Camila, afinado; dos renders iguales
dan el mismo archivo. Sin `--bank`, el WAV es idéntico al de la spec 022.

## 4. Prueba de escucha (SC-2301)

```bash
make voz-escucha BANCO=~/bancos/"Camila Melodia Act2"   # palabras nuevas, en target/escucha
```

El autor escucha sin ver las respuestas y anota en `escucha/resultados.md`. Aprobado: ≥ 21 de 30 palabras
y 5 de 5 vocales. Se repite con MARIAN DIVINO.

## 5. Panel y estudio

```bash
sinte-voz play --bank ~/bancos/"Camila Melodia Act2" --lyric "can-ta y no llo-res"
```

Elegir otro banco con el botón de carpeta; cambiar ENGINE con notas sonando (sin clics); guardar un preset
con banco, cerrarlo y abrirlo. En Sinte Studio: pista VOZ con banco, reproducir y exportar.

## 6. Banco propio

```bash
sinte-voz banco lista --salida lista.txt      # grabar cada línea en un WAV
sinte-voz banco oto ~/bancos/mi-voz            # genera oto.ini y .frq
sinte-voz banco info ~/bancos/mi-voz
```

Esperado: ≥ 90 % de los alias usables sin corregir (SC-2307).

## 7. Web y MCP

- Web: `make web`, abrir `voz/`, cargar el `.zip` del banco.
- MCP: copiar el banco a `<carpeta>/voz/bancos/camila/` y pedir `voz_render` con `"bank": "camila"`.
