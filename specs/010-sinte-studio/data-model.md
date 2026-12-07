# Data Model: Sinte Studio (010)

## Tiempo

| Tipo | Representación | Reglas |
|------|----------------|--------|
| Tick | `u64` | `TICKS_PER_BEAT = 960`, `BEATS_PER_BAR = 4` ⇒ `TICKS_PER_BAR = 3840` |
| Límite | `STUDIO_MAX_BARS = 512` ⇒ `STUDIO_MAX_TICKS = 1 966 080` | nada se coloca ni dura más allá |
| Posición visible | compás `tick / 3840 + 1`, tiempo `(tick % 3840) / 960 + 1` | — |

## Parámetros de estudio (`StudioParamId`, 35)

| Parámetro | Rango | Defecto | Tipo | Unidad |
|-----------|-------|---------|------|--------|
| `track{n}_volume` (n = 1–8) | 0 – 2 (lineal) | 1 | continuo | Decibels |
| `track{n}_pan` | −1 – 1 | 0 | continuo | Pan |
| `track{n}_mute` | 0/1 | 0 | toggle | — |
| `track{n}_solo` | 0/1 | 0 | toggle | — |
| `master_volume` | 0 – 2 | 0,8 | continuo | Decibels |
| `tempo` | 40 – 300 | 120 | continuo | Bpm |
| `metronome` | 0/1 | 0 | toggle | — |

Audible(n) = `!mute(n) && (ningún solo || solo(n))`.

## Arreglo (GUI y archivo)

```text
ClipNote  { offset: u64, length: u64 (≥ 1), note: Note, velocity: 1..=127 }   // offset + length ≤ clip.length
Clip      { track: TrackIndex(0..8), start: u64, length: u64 (múltiplo de TICKS_PER_BAR, ≥ 1 compás),
            notes: Vec<ClipNote> (ordenadas por offset) }                     // start + length ≤ MAX_TICKS
Arrangement { clips: Vec<Clip> }   // ≤ 256 clips, ≤ 65 536 notas en total
```

Operaciones (puras, devuelven `Result<_, ArrangementError>` al violar un límite): `add`, `move_to(clip, start)`
(ajuste a la negra, saturado a `[0, MAX_TICKS − length]`), `duplicate(clip)` (copia en `start + length`),
`remove(clip)`, `remove_track(track)`, `end_tick()`, `note_count()`.

## Song (compilada, solo lectura en el audio)

```text
SongEvent { tick: u64, event: NoteEvent }   // NoteOn en start+offset, NoteOff en min(fin nota, fin clip)
Song      { tracks: [Vec<SongEvent>; 8] }   // ordenado por (tick, NoteOff antes que NoteOn)
```

## Toma

```text
RecorderMessage = Started { track, tick } | Note { tick, event } | Stopped { tick }
Take → Option<Clip>: start = floor_bar(Started.tick); end = ceil_bar(max(Stopped.tick, última nota) + 1);
notas emparejadas On/Off por número; las abiertas se cierran en Stopped.tick; sin notas ⇒ None.
```

## Estado compartido (`StudioShared`, solo atómicos)

| Campo | Tipo | Escribe | Lee |
|-------|------|---------|-----|
| `params` | `ParamStoreOf<StudioParamId>` | GUI | audio |
| `slots[i].kind` | `AtomicU8` (0 vacía, 1 SINTE, 2 DRUMS) | GUI | audio |
| `slots[i].synth` / `drums` | `Arc<ParamStore>` / `Arc<DrumShared>` | GUI (panel) | audio |
| `slots[i].metrics` | `Arc<EngineMetrics>` | audio | panel incrustado |
| `slots[i].peak` | `[AtomicU32; 2]` | audio | mezclador |
| `selected` | `AtomicU8` (`u8::MAX` = ninguna) | GUI | audio |
| `play_request`, `record_request` | `AtomicBool` | GUI | audio |
| `locate_request` | `AtomicU64` (`u64::MAX` = nada) | GUI | audio (`swap`) |
| `position`, `playing`, `recording` | `AtomicU64`, `AtomicBool` × 2 | audio | GUI |

## Proyecto (archivo)

Ver [contracts/project-format.md](contracts/project-format.md).
