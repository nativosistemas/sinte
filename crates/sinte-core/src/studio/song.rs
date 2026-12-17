//! Canción compilada (research R4): los eventos de nota de cada pista, ordenados, listos para que
//! el audio los recorra sin buscar ni reservar. Viaja al audio en un `Box` por una cola `rtrb`, y
//! la canción anterior vuelve por otra cola para soltarse fuera del hilo de audio.

use super::arrangement::{Arrangement, Clip, TrackIndex};
use super::automation::Lane;
use crate::constants::{STUDIO_MAX_TRACKS, STUDIO_SONG_QUEUE_CAPACITY};
use crate::events::NoteEvent;
use crate::singer::{SungSyllable, analyze, assign};

/// Evento de una pista en una posición absoluta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SongEvent {
    /// Posición (ticks).
    pub tick: u64,
    /// Evento.
    pub event: NoteEvent,
}

/// Eventos de las 8 pistas, cada lista ordenada por posición (los Note Off antes que los Note On
/// de la misma posición, para que una nota repetida se vuelva a disparar).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Song {
    tracks: [Vec<SongEvent>; STUDIO_MAX_TRACKS],
    /// Sílaba de cada evento de las pistas VOZ, en paralelo con `tracks` (spec 022).
    lyrics: [Vec<Option<SungSyllable>>; STUDIO_MAX_TRACKS],
    lanes: Vec<Lane>,
}

impl Song {
    /// Eventos de una pista.
    pub fn track(&self, track: TrackIndex) -> &[SongEvent] {
        self.tracks.get(track.get()).map_or(&[], Vec::as_slice)
    }

    /// Índice del primer evento de `track` con posición `≥ tick` (RT: búsqueda binaria).
    pub fn first_at_or_after(&self, track: TrackIndex, tick: u64) -> usize {
        self.track(track).partition_point(|e| e.tick < tick)
    }

    /// Sílaba del evento `event` de `track` (`None` si no es un Note On con letra). RT.
    pub fn syllable_at(&self, track: TrackIndex, event: usize) -> Option<SungSyllable> {
        self.lyrics
            .get(track.get())
            .and_then(|l| l.get(event))
            .copied()
            .flatten()
    }

    /// Carriles de automatización (spec 011).
    pub fn lanes(&self) -> &[Lane] {
        &self.lanes
    }

    /// Eventos en total.
    pub fn len(&self) -> usize {
        self.tracks.iter().map(Vec::len).sum()
    }

    /// `true` si no hay eventos.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Orden de los eventos en la misma posición: Note Off primero.
fn order(event: &SongEvent) -> (u64, u8, u8) {
    match event.event {
        NoteEvent::NoteOff { note } => (event.tick, 0, note.value()),
        NoteEvent::AllNotesOff => (event.tick, 1, 0),
        NoteEvent::NoteOn { note, .. } => (event.tick, 2, note.value()),
    }
}

/// Compila el arreglo: cada nota da un Note On en su inicio y un Note Off en su fin, recortado al
/// final de su clip.
pub fn compile(arrangement: &Arrangement) -> Song {
    let mut song = Song::default();
    let mut tagged: [Vec<(SongEvent, Option<SungSyllable>)>; STUDIO_MAX_TRACKS] =
        std::array::from_fn(|_| Vec::new());
    for clip in arrangement.clips() {
        let Some(events) = tagged.get_mut(clip.track().get()) else {
            continue;
        };
        let syllables = clip_syllables(clip);
        for (i, note) in clip.notes().iter().enumerate() {
            let on = clip.start() + note.offset;
            let off = clip.start() + note.end().min(clip.length());
            let syllable = syllables.get(i).copied().flatten();
            events.push((
                SongEvent {
                    tick: on,
                    event: NoteEvent::note_on(note.note, note.velocity),
                },
                syllable,
            ));
            events.push((
                SongEvent {
                    tick: off,
                    event: NoteEvent::NoteOff { note: note.note },
                },
                None,
            ));
        }
    }
    for ((events, lyrics), tagged) in song
        .tracks
        .iter_mut()
        .zip(song.lyrics.iter_mut())
        .zip(tagged.iter_mut())
    {
        tagged.sort_by_key(|(event, _)| order(event));
        let has_lyrics = tagged.iter().any(|(_, s)| s.is_some());
        for (event, syllable) in tagged.drain(..) {
            events.push(event);
            if has_lyrics {
                lyrics.push(syllable);
            }
        }
    }
    song.lanes = arrangement.lanes().to_vec();
    song
}

/// Sílaba de cada nota del clip, en el orden de sus notas (vacío si no tiene letra o no se
/// puede analizar: el proyecto ya validó la letra al cargarla).
pub fn clip_syllables(clip: &Clip) -> Vec<Option<SungSyllable>> {
    let Some(analysis) = clip.lyric().and_then(|l| analyze(l).ok()) else {
        return Vec::new();
    };
    let notes: Vec<(u64, u8)> = clip
        .notes()
        .iter()
        .map(|n| (n.offset, n.note.value()))
        .collect();
    assign(&analysis, &notes).syllables
}

/// Extremo de la GUI: envía canciones nuevas y suelta las que devuelve el audio.
pub struct SongSender {
    to_audio: rtrb::Producer<Box<Song>>,
    from_audio: rtrb::Consumer<Box<Song>>,
}

/// Extremo del audio: cambia la canción actual por la más reciente sin reservar ni soltar.
pub struct SongReceiver {
    from_gui: rtrb::Consumer<Box<Song>>,
    to_gui: rtrb::Producer<Box<Song>>,
}

impl std::fmt::Debug for SongSender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SongSender").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for SongReceiver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SongReceiver").finish_non_exhaustive()
    }
}

/// Crea las dos colas (capacidad fija). Reserva memoria solo aquí.
pub fn song_channel() -> (SongSender, SongReceiver) {
    let (to_audio, from_gui) = rtrb::RingBuffer::new(STUDIO_SONG_QUEUE_CAPACITY);
    let (to_gui, from_audio) = rtrb::RingBuffer::new(STUDIO_SONG_QUEUE_CAPACITY);
    (
        SongSender {
            to_audio,
            from_audio,
        },
        SongReceiver { from_gui, to_gui },
    )
}

impl SongSender {
    /// Suelta las canciones que el audio ya no usa; devuelve cuántas.
    pub fn collect(&mut self) -> usize {
        let mut count = 0;
        while self.from_audio.pop().is_ok() {
            count += 1;
        }
        count
    }

    /// Envía una canción (antes recoge las viejas).
    ///
    /// # Errors
    /// Devuelve la canción si la cola está llena; se puede reintentar en el siguiente frame.
    pub fn send(&mut self, song: Song) -> Result<(), Box<Song>> {
        self.collect();
        self.to_audio
            .push(Box::new(song))
            .map_err(|rtrb::PushError::Full(song)| song)
    }
}

impl SongReceiver {
    /// Cambia `current` por la canción más reciente que haya llegado, devolviendo cada canción
    /// sustituida a la GUI. Solo saca una canción si hay hueco para devolver la anterior, así que
    /// el audio nunca suelta memoria. RT. Devuelve `true` si cambió.
    pub fn swap_into(&mut self, current: &mut Box<Song>) -> bool {
        let mut swapped = false;
        while self.to_gui.slots() > 0 {
            let Ok(next) = self.from_gui.pop() else {
                break;
            };
            let old = std::mem::replace(current, next);
            // Hay hueco (comprobado arriba) y este es el único productor: no puede fallar.
            if let Err(rtrb::PushError::Full(old)) = self.to_gui.push(old) {
                // Inalcanzable; si ocurriera, no soltamos memoria en el audio.
                std::mem::forget(old);
            }
            swapped = true;
        }
        swapped
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::TICKS_PER_BAR;
    use crate::events::Note;
    use crate::studio::arrangement::{Clip, ClipNote};

    fn t(i: usize) -> TrackIndex {
        TrackIndex::new(i).unwrap_or_else(|| unreachable!())
    }

    fn n(v: u8) -> Note {
        Note::new(v).unwrap_or(Note::LOWEST)
    }

    fn note(offset: u64, length: u64, value: u8) -> ClipNote {
        ClipNote {
            offset,
            length,
            note: n(value),
            velocity: 90,
        }
    }

    #[test]
    fn compile_orders_events_and_puts_offs_first() {
        let mut a = Arrangement::new();
        let clip = Clip::new(
            t(2),
            TICKS_PER_BAR,
            TICKS_PER_BAR,
            vec![note(480, 480, 62), note(0, 480, 60)],
        )
        .unwrap_or_else(|_| unreachable!());
        a.add(clip).unwrap_or_default();
        let song = compile(&a);
        let events = song.track(t(2));
        let ticks: Vec<u64> = events.iter().map(|e| e.tick).collect();
        assert_eq!(ticks, vec![3_840, 4_320, 4_320, 4_800]);
        assert!(matches!(
            events.get(1).map(|e| e.event),
            Some(NoteEvent::NoteOff { .. })
        ));
        assert_eq!(song.track(t(0)).len(), 0);
        assert_eq!(song.len(), 4);
        assert_eq!(song.first_at_or_after(t(2), 4_000), 1);
        assert_eq!(song.first_at_or_after(t(2), 10_000), 4);
    }

    #[test]
    fn notes_are_cut_at_the_clip_end() {
        let mut a = Arrangement::new();
        let clip = Clip::new(t(0), 0, TICKS_PER_BAR, vec![note(3_000, 840, 60)])
            .unwrap_or_else(|_| unreachable!());
        a.add(clip).unwrap_or_default();
        let song = compile(&a);
        assert_eq!(song.track(t(0)).last().map(|e| e.tick), Some(3_840));
    }

    #[test]
    fn songs_travel_and_come_back_to_be_dropped() {
        let (mut tx, mut rx) = song_channel();
        let mut current = Box::new(Song::default());
        assert!(!rx.swap_into(&mut current));
        let mut a = Arrangement::new();
        a.add(
            Clip::new(t(0), 0, TICKS_PER_BAR, vec![note(0, 1, 60)])
                .unwrap_or_else(|_| unreachable!()),
        )
        .unwrap_or_default();
        assert!(tx.send(compile(&a)).is_ok());
        assert!(tx.send(Song::default()).is_ok());
        assert!(rx.swap_into(&mut current));
        assert!(current.is_empty(), "gana la más reciente");
        assert_eq!(tx.collect(), 2);
    }

    #[test]
    fn audio_never_takes_a_song_without_room_to_return_the_old_one() {
        let (mut tx, mut rx) = song_channel();
        let mut current = Box::new(Song::default());
        for _ in 0..STUDIO_SONG_QUEUE_CAPACITY {
            assert!(tx.to_audio.push(Box::new(Song::default())).is_ok());
        }
        assert!(rx.swap_into(&mut current));
        // La cola de vuelta está llena: el audio no saca más.
        assert!(tx.to_audio.push(Box::new(Song::default())).is_ok());
        assert!(!rx.swap_into(&mut current));
        assert_eq!(tx.collect(), STUDIO_SONG_QUEUE_CAPACITY);
        assert!(rx.swap_into(&mut current));
    }
}
