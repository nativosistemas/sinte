//! Toma en curso (data-model «Toma»): reúne las notas en vivo que publica el audio y, al parar, da
//! el clip. Fuera del hilo de audio.

use super::arrangement::{Clip, ClipNote, TrackIndex};
use super::time::{bar_ceil, bar_floor};
use crate::constants::{STUDIO_MAX_NOTES, TICKS_PER_BAR};
use crate::events::{Note, NoteEvent};

/// Nota abierta (pulsada y aún sin soltar).
#[derive(Debug, Clone, Copy)]
struct Open {
    note: Note,
    velocity: u8,
    tick: u64,
}

/// Nota cerrada en posiciones absolutas.
#[derive(Debug, Clone, Copy)]
struct Closed {
    start: u64,
    end: u64,
    note: Note,
    velocity: u8,
}

/// Toma en curso de una pista.
#[derive(Debug, Clone)]
pub struct Take {
    track: TrackIndex,
    start: u64,
    open: Vec<Open>,
    closed: Vec<Closed>,
    truncated: bool,
}

impl Take {
    /// Toma que empieza en `tick` en `track`.
    pub fn new(track: TrackIndex, tick: u64) -> Self {
        Self {
            track,
            start: tick,
            open: Vec::new(),
            closed: Vec::new(),
            truncated: false,
        }
    }

    /// Pista que graba.
    pub const fn track(&self) -> TrackIndex {
        self.track
    }

    /// `true` si se dejaron de añadir notas por el límite.
    pub const fn is_truncated(&self) -> bool {
        self.truncated
    }

    /// Notas ya grabadas (abiertas y cerradas).
    pub fn note_count(&self) -> usize {
        self.open.len() + self.closed.len()
    }

    /// Añade un evento en vivo que sonó en `tick`. `capacity` = notas que aún caben en el proyecto.
    pub fn push(&mut self, tick: u64, event: NoteEvent, capacity: usize) {
        match event {
            NoteEvent::NoteOn { note, velocity } => {
                self.close(note, tick);
                if self.note_count() >= capacity.min(STUDIO_MAX_NOTES) {
                    self.truncated = true;
                    return;
                }
                self.open.push(Open {
                    note,
                    velocity,
                    tick,
                });
            }
            NoteEvent::NoteOff { note } => self.close(note, tick),
            NoteEvent::AllNotesOff => self.close_all(tick),
        }
    }

    fn close(&mut self, note: Note, tick: u64) {
        if let Some(i) = self.open.iter().position(|o| o.note == note) {
            let open = self.open.swap_remove(i);
            self.closed.push(Closed {
                start: open.tick,
                end: tick.max(open.tick + 1),
                note,
                velocity: open.velocity,
            });
        }
    }

    fn close_all(&mut self, tick: u64) {
        while let Some(open) = self.open.first().copied() {
            self.close(open.note, tick);
        }
    }

    /// Cierra la toma en `tick` y devuelve su clip, o `None` si no se tocó nada. El clip va del
    /// inicio del compás donde empezó la toma al final del compás donde acabó.
    pub fn finish(mut self, tick: u64) -> Option<Clip> {
        self.close_all(tick);
        let first = self.closed.iter().map(|n| n.start).min()?;
        let last = self.closed.iter().map(|n| n.end).max().unwrap_or(first);
        let start = bar_floor(self.start.min(first));
        let end = bar_ceil(tick.max(last).max(start + 1)).max(start + TICKS_PER_BAR);
        let notes = self
            .closed
            .iter()
            .map(|n| ClipNote {
                offset: n.start - start,
                length: n.end.min(end) - n.start,
                note: n.note,
                velocity: n.velocity,
            })
            .filter(|n| n.length >= 1)
            .collect();
        Clip::new(self.track, start, end - start, notes).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t() -> TrackIndex {
        TrackIndex::new(1).unwrap_or_else(|| unreachable!())
    }

    fn n(v: u8) -> Note {
        Note::new(v).unwrap_or(Note::LOWEST)
    }

    fn on(v: u8) -> NoteEvent {
        NoteEvent::note_on(n(v), 90)
    }

    fn off(v: u8) -> NoteEvent {
        NoteEvent::NoteOff { note: n(v) }
    }

    #[test]
    fn take_becomes_a_bar_aligned_clip() {
        let mut take = Take::new(t(), 4_000);
        take.push(4_100, on(60), usize::MAX);
        take.push(4_500, off(60), usize::MAX);
        take.push(9_000, on(62), usize::MAX);
        take.push(9_960, off(62), usize::MAX);
        let clip = take.finish(10_000).unwrap_or_else(|| unreachable!());
        assert_eq!(clip.track(), t());
        assert_eq!((clip.start(), clip.end()), (3_840, 11_520));
        let notes: Vec<(u64, u64, u8, u8)> = clip
            .notes()
            .iter()
            .map(|n| (n.offset, n.length, n.note.value(), n.velocity))
            .collect();
        assert_eq!(notes, vec![(260, 400, 60, 90), (5_160, 960, 62, 90)]);
    }

    #[test]
    fn held_notes_close_at_stop_and_empty_takes_give_nothing() {
        let mut take = Take::new(t(), 0);
        take.push(100, on(40), usize::MAX);
        let clip = take.finish(2_000).unwrap_or_else(|| unreachable!());
        assert_eq!(clip.notes().first().map(|n| n.length), Some(1_900));
        assert_eq!(clip.length(), 3_840);
        assert!(Take::new(t(), 0).finish(50_000).is_none());
        let mut only_off = Take::new(t(), 0);
        only_off.push(10, off(60), usize::MAX);
        assert!(only_off.finish(100).is_none());
    }

    #[test]
    fn repeated_note_and_all_notes_off() {
        let mut take = Take::new(t(), 0);
        take.push(0, on(36), usize::MAX);
        take.push(0, on(36), usize::MAX);
        take.push(480, on(38), usize::MAX);
        take.push(500, NoteEvent::AllNotesOff, usize::MAX);
        let clip = take.finish(600).unwrap_or_else(|| unreachable!());
        assert_eq!(
            clip.notes().len(),
            3,
            "la repetida cierra la anterior (dura 1 tick)"
        );
        assert!(clip.notes().iter().all(|n| n.length >= 1));
    }

    #[test]
    fn note_limit_truncates() {
        let mut take = Take::new(t(), 0);
        for i in 0..10 {
            take.push(i * 10, on(60 + u8::try_from(i).unwrap_or(0)), 4);
        }
        assert!(take.is_truncated());
        assert_eq!(take.note_count(), 4);
    }
}
