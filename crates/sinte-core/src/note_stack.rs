//! Pila monofónica de notas pulsadas con prioridad a la última (FR-003). Capacidad fija.

use crate::constants::MAX_HELD_NOTES;
use crate::events::Note;

/// Pila de notas pulsadas sin reservas de memoria.
#[derive(Debug, Clone)]
pub struct NoteStack {
    notes: [Note; MAX_HELD_NOTES],
    len: usize,
}

impl Default for NoteStack {
    fn default() -> Self {
        Self::new()
    }
}

impl NoteStack {
    /// Pila vacía.
    pub const fn new() -> Self {
        // El valor de relleno nunca se lee: solo se usan las primeras `len` posiciones.
        Self {
            notes: [Note::LOWEST; MAX_HELD_NOTES],
            len: 0,
        }
    }

    fn held(&self) -> &[Note] {
        self.notes.get(..self.len).unwrap_or(&[])
    }

    /// Añade (o mueve a la cima) una nota. Devuelve `false` si la pila está llena.
    pub fn push(&mut self, note: Note) -> bool {
        self.remove(note);
        match self.notes.get_mut(self.len) {
            Some(slot) => {
                *slot = note;
                self.len += 1;
                true
            }
            None => false,
        }
    }

    /// Quita una nota. Devuelve `true` si estaba pulsada.
    pub fn remove(&mut self, note: Note) -> bool {
        let Some(pos) = self.held().iter().position(|n| *n == note) else {
            return false;
        };
        self.notes.copy_within(pos + 1..self.len, pos);
        self.len -= 1;
        true
    }

    /// Nota con prioridad (la última pulsada que sigue pulsada).
    pub fn top(&self) -> Option<Note> {
        self.held().last().copied()
    }

    /// Vacía la pila.
    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Número de notas pulsadas.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// `true` si no hay notas pulsadas.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(v: u8) -> Note {
        Note::new(v).unwrap()
    }

    #[test]
    fn last_note_priority() {
        let mut s = NoteStack::new();
        s.push(n(60));
        s.push(n(64));
        assert_eq!(s.top(), Some(n(64)));
        s.remove(n(64));
        assert_eq!(s.top(), Some(n(60)));
    }

    #[test]
    fn removing_middle_keeps_order() {
        let mut s = NoteStack::new();
        for v in [60, 62, 64] {
            s.push(n(v));
        }
        assert!(s.remove(n(62)));
        assert_eq!(s.top(), Some(n(64)));
        s.remove(n(64));
        assert_eq!(s.top(), Some(n(60)));
    }

    #[test]
    fn duplicate_moves_to_top() {
        let mut s = NoteStack::new();
        s.push(n(60));
        s.push(n(64));
        s.push(n(60));
        assert_eq!(s.len(), 2);
        assert_eq!(s.top(), Some(n(60)));
    }

    #[test]
    fn capacity_is_bounded() {
        let mut s = NoteStack::new();
        for v in 0..16 {
            assert!(s.push(n(v)));
        }
        assert!(!s.push(n(100)));
        assert_eq!(s.len(), 16);
        assert_eq!(s.top(), Some(n(15)));
    }

    #[test]
    fn remove_unknown_and_clear() {
        let mut s = NoteStack::default();
        assert!(!s.remove(n(1)));
        s.push(n(1));
        s.clear();
        assert!(s.is_empty());
        assert_eq!(s.top(), None);
    }
}
