# Implementation Plan: Sinte Voz con bancos de voz grabados (023)

**Branch**: `023-voz-concatenativa` | **Date**: 2026-12-18 | **Spec**: [spec.md](spec.md)
**Input**: especificación de `specs/023-voz-concatenativa/spec.md`

## Summary

Un segundo motor de Sinte Voz que canta con **voz grabada**: lee bancos de UTAU (`oto.ini` + WAV), traduce
al cargar sus alias a una **tabla de unidades** del español (con mapas `es-vccv`, `ja-vcv` y `cv`) y, en el
audio, une fragmentos con **TD-PSOLA** siguiendo la articulación de la spec 022 (silabeo, G2P, tiempos,
vibrato, portamento). Entra como `BankBackend` detrás del mismo `VoiceBackend`; un `DualBackend` y el
parámetro **ENGINE** eligen entre formantes y banco. Formantes sigue siendo el predeterminado y todo lo de la
022 suena igual sin banco.

Bancos de prueba reales: MARIAN DIVINO y Camila Melodía Act2.4, siempre desde una carpeta del autor, nunca en
el repositorio. Los tests automáticos usan un banco sintético generado con el motor de formantes (R11).

## Technical Context

**Language/Version**: Rust 2024, toolchain fijado en `rust-toolchain.toml` (1.99.1).
**Primary Dependencies**: las del workspace; nuevas: `encoding_rs` (R2, `sinte-preset`) y `zip` sin
`default-features`, con `deflate` (R10, solo `sinte-web` para `wasm32`).
**Storage**: bancos en carpetas del usuario; presets, partituras y proyectos guardan la referencia (R8).
**Testing**: `cargo test` (unitarios, integración offline con el banco sintético, proptest con bancos y
`oto.ini` aleatorios), e2e del CLI, protocolo MCP, smoke de GUI, benchmark `singer_bank`.
**Target Platform**: Linux, macOS, Windows y navegador (`wasm32`).
**Project Type**: workspace de crates (núcleo DSP, formatos, audio, GUI, app, web, MCP).
**Performance Goals**: una voz con banco y efectos < 15 % de un núcleo a 48 kHz, bloques de 128 (SC-2305);
carga de 150 MB de WAV < 5 s (SC-2306).
**Constraints**: callback sin reservas, locks, E/S ni pánicos; banco inmutable compartido por `Arc` con cola de
retiro; ≤ 512 MiB por banco.
**Scale/Scope**: 1 parámetro nuevo (24), 3 mapas de alias, 1 motor nuevo, 1 subcomando de CLI, 1
herramienta MCP, cambios en 3 formatos de archivo.

## Decisiones de bajo nivel fijadas (no negociables para los agentes)

1. **Formato**: UTAU tal cual ([oto-format](contracts/oto-format.md)); sin conversión a un formato propio.
2. **Texto**: `encoding_rs` en `sinte-preset`; `sinte-core` recibe alias ya decodificados (`&str`).
3. **Selección**: tabla de unidades precalculada al cargar; en el audio solo índices (R3). Las próximas
   unidades (`UnitCue`) viajan en `VoiceFrame` (data-model).
4. **Síntesis**: TD-PSOLA con marcas calculadas al cargar (`.frq` o YIN); zona fija a velocidad 1, resto
   estirado; fundido de potencia constante en `overlap` (R5).
5. **Memoria**: muestras `f32` mono a su frecuencia original (conversión al leer cada grano),
   `Arc<VoiceBank>` por `rtrb` con cola de retiro (patrón de `SampleSwap`, spec 014).
6. **Motor dual**: `DualBackend` (motor predeterminado de `Singer`) con fundido de 20 ms; sin banco o con ENGINE = formantes, la salida es
   idéntica bit a bit a la de la 022 (el `BankBackend` no toca el ruido ni el estado compartido).
7. **Casts**: las posiciones fraccionarias de lectura (`f64` → índice) usan los mismos `#[allow]` auditados
   de `sampler/voice.rs`, con comprobación de rango antes; nada de indexado sin comprobar.
8. **Sin terceros en el repositorio**: ni bancos ni WAV derivados de bancos de terceros; los fixtures se
   generan en los tests.

## Constitution Check

*GATE: verificado antes de la fase 0 y re-verificado tras la fase 1.*

| Principio | Cumplimiento | Estado |
|-----------|--------------|--------|
| I. Tiempo real | Carga, decodificación, remuestreo, marcas y tabla de unidades fuera del audio. Al audio llega un `Arc<VoiceBank>` por `rtrb` y el anterior vuelve por la cola de retiro. El `BankBackend` tiene estado de tamaño fijo (dos `FragmentPlayer`); elegir un fragmento es leer un índice. Sin `unwrap`/`expect`/indexado sin comprobar. El test de contrato con contador de reservas se extiende a `Singer::with_bank` con cambios de banco durante el render. | ✅ |
| II. Numérico | Muestras `f32`; f0 y posiciones en `f64`; casts solo con los `#[allow]` auditados (decisión 7). Valores del `oto.ini` finitos y acotados antes de convertirse a frames. | ✅ |
| III. Seguro | Bancos, `.zip`, `oto.ini`, `.frq` y `prefix.map` son entradas no confiables: rutas confinadas a la carpeta, sin enlaces, límites de bytes, líneas, fragmentos y duración; tamaños del `.zip` comprobados antes de descomprimir; proptest con bancos aleatorios. Mensajes sin rutas absolutas. Licencias: ningún banco de terceros en el repositorio. | ✅ |
| IV. Test-first | Unitarios de lectura y mapas (tabla de palabras de la 022 contra los alias de un banco sintético), PSOLA (afinación ±10 cents, duración ±1 bloque), determinismo, bloques, proptest, e2e del CLI, protocolo MCP, smoke de GUI. Cobertura de `sinte-core` ≥ 85 %. | ✅ |
| V. Capas / SOLID | `sinte-core` sin E/S: recibe alias decodificados y muestras. Lectura de carpetas, codificaciones, WAV y `.zip` en `sinte-preset`/`sinte-web`. O: el motor nuevo es otro `VoiceBackend`; el articulador no cambia salvo el contexto que agrega al `VoiceFrame`. DRY: reutiliza el remuestreador y la lectura de WAV del sampler, `Svf`, `Effects`. | ✅ |
| VI. Observabilidad | Eventos `bank_loaded`, `bank_rejected`, `bank_swapped`, `oto_generated` ([logging-events](contracts/logging-events.md)). El audio no registra. | ✅ |
| VII. Clean code | Constantes con unidad en `constants.rs`; mapas como tablas `const`; `pedantic` + `missing_docs`. | ✅ |
| VIII. YAGNI | Sin streaming desde disco, sin «appends», sin WORLD; un solo algoritmo de síntesis. | ✅ |
| IX. Interfaz | Controles nuevos solo de `widgets/`: un selector de carpeta (reutiliza el botón LOAD del sampler) y la elección ENGINE (reutiliza el selector de VOWEL). Entran en `hit_rects()`; TENSION, BREATH, FORMANT y VOWEL se muestran inactivos con banco. | ✅ |
| Restricciones técnicas | Dos dependencias nuevas, justificadas en R2 y R10; `cargo deny` y `cargo audit` en verde. | ✅ |

Re-verificación tras la fase 1: sin cambios. 24 parámetros ≤ 64. Ninguna decisión exige enmendar la
constitución. La lista de binarios web de `CLAUDE.md` no cambia.

### Precisiones a la spec (sin cambiar su alcance)

- FR-2302 pide leer `prefix.map`: se leen tonos por prefijo y sufijo; las «appends» siguen fuera.
- FR-2310 («`sinte-voz banco` genera el `oto.ini`»): también genera los `.frq` que falten (R5, R9).
- La spec admite WAV en «cualquier programa»: la guía de la lista recomienda mono, 44,1 o 48 kHz, 16 o 24
  bits; se acepta todo lo que lista [oto-format](contracts/oto-format.md).

## Project Structure

### Documentation (this feature)

```text
specs/023-voz-concatenativa/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/  oto-format.md, alias-maps.md, file-formats.md, cli.md, mcp-tools.md,
│               logging-events.md, core-api.md
├── checklists/requirements.md
└── tasks.md          (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/sinte-core/src/singer/bank/
├── mod.rs            VoiceBank, Fragment, BankParts, AliasScheme
├── units.rs          UnitTable, UnitKey, clusters del español, UnitTableBuilder (mapas)
├── maps.rs           mapas es-vccv, ja-vcv, cv y sustitutos (tablas const)
├── kana.rs           romaji → kana
├── pitch.rs          YIN y marcas de período (se usan al cargar)
├── psola.rs          FragmentPlayer (TD-PSOLA)
├── backend.rs        BankBackend
├── dual.rs           DualBackend
└── link.rs           BankSender, BankLink
crates/sinte-core/src/singer/{backend.rs, articulator.rs, params.rs, engine.rs}   contexto, ENGINE, with_bank
crates/sinte-core/benches/singer_bank.rs
crates/sinte-preset/src/singer/bank/  load.rs (carpeta), oto.rs, frq.rs, prefix.rs, text.rs (codificaciones),
                                      report.rs, synthetic.rs (banco de prueba), oto_gen.rs (banco propio)
crates/sinte-preset/src/singer/{format.rs, score.rs}, src/studio/format.rs      referencias a bancos
crates/sinte-gui/src/singer/  selector de banco, ENGINE, informe; studio: banco por pista VOZ
crates/sinte-app/src/singer/  --bank/--engine/--scheme; bank.rs (info, lista, oto)
crates/sinte-web/src/web/voz.rs   carga de .zip
crates/sinte-mcp/src/tools/voz.rs  bank, engine, voz_bank_info; workspace: voz/bancos (solo lectura)
assets/voz/lista-es-vccv.txt
```

## Riesgos y orden recomendado

1. **Calidad de PSOLA en consonantes**: los granos de las zonas sordas se copian sin cambio de altura (marcas
   fijas); si suenan con artefactos, se reproduce la zona fija sin PSOLA (copia directa con fundido).
2. **Alineación con la articulación**: el `preutterance` del banco y el adelanto de las consonantes de la 022
   pueden no coincidir; manda el banco (como en UTAU) dentro del límite `MAX_ONSET_LEAD_MS`.
3. **Mapas incompletos**: la cobertura real se mide con `banco info` sobre MARIAN y Camila antes de la prueba
   de escucha; los sustitutos se ajustan con la tabla de palabras.
4. **Memoria**: ≈ 200 MB por banco grande en `f32`; si molesta, cargar solo los alias de la tabla de unidades.

Orden: lectura y tabla de unidades (sin audio) → PSOLA con el banco sintético → `BankBackend` y CLI `render`
(Historia 1, prueba de escucha) → `DualBackend`, ENGINE, panel y estudio (Historia 2) → lista y `oto`
automático (Historia 3) → web y MCP (Historias 4 y 5).

## Complexity Tracking

| Desvío | Por qué hace falta | Alternativa más simple descartada |
|--------|--------------------|-----------------------------------|
| Dos dependencias nuevas (`encoding_rs`, `zip`) | Shift-JIS en bancos reales; bancos web en `.zip` | Tablas propias de Shift-JIS y descompresor propio: más código sin pruebas de terceros |
| `VoiceFrame` gana 4 campos | El motor de banco necesita las próximas unidades y sus anclas | Que el motor rehaga la articulación: duplicaría la 022 |
