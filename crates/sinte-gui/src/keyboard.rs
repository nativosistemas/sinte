//! Teclado del ordenador como teclado de piano (FR-004).
//!
//! Fila central `A W S E D F T G Y H U J K O L` = C … D (una octava y media).
//! `Z` / `X` bajan / suben la octava. Octava inicial 4 ⇒ `A` = C4 (MIDI 60).

use egui::Key;
use sinte_core::Note;
use std::collections::HashMap;

/// Octava inicial.
pub const DEFAULT_OCTAVE: u8 = 4;
/// Octava mínima.
pub const MIN_OCTAVE: u8 = 0;
/// Octava máxima.
pub const MAX_OCTAVE: u8 = 8;

/// Semitono relativo a C para cada tecla del piano.
pub fn semitone_for_key(key: Key) -> Option<u8> {
    let semitone = match key {
        Key::A => 0,
        Key::W => 1,
        Key::S => 2,
        Key::E => 3,
        Key::D => 4,
        Key::F => 5,
        Key::T => 6,
        Key::G => 7,
        Key::Y => 8,
        Key::H => 9,
        Key::U => 10,
        Key::J => 11,
        Key::K => 12,
        Key::O => 13,
        Key::L => 14,
        _ => return None,
    };
    Some(semitone)
}

/// Letra de la tecla del ordenador que toca `semitone` (relativo al C de la octava base),
/// para rotular el teclado en pantalla. Inversa de [`semitone_for_key`].
pub fn key_hint(semitone: u8) -> Option<&'static str> {
    const HINTS: [&str; 15] = [
        "A", "W", "S", "E", "D", "F", "T", "G", "Y", "H", "U", "J", "K", "O", "L",
    ];
    HINTS.get(usize::from(semitone)).copied()
}

/// Nota MIDI de un semitono en una octava (C4 = 60). `None` si sale de 0..=127.
pub fn note_for(octave: u8, semitone: u8) -> Option<Note> {
    let value = u16::from(octave)
        .checked_add(1)?
        .checked_mul(12)?
        .checked_add(u16::from(semitone))?;
    Note::new(u8::try_from(value).ok()?)
}

/// Acción producida por una tecla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    /// Pulsar nota.
    NoteOn(Note),
    /// Soltar nota.
    NoteOff(Note),
    /// Cambio de octava (nueva octava).
    Octave(u8),
}

/// Estado del teclado: octava actual y teclas pulsadas (para soltar la nota correcta
/// aunque la octava cambie mientras se mantiene la tecla).
#[derive(Debug, Clone)]
pub struct KeyboardState {
    octave: u8,
    held: HashMap<Key, Note>,
}

impl Default for KeyboardState {
    fn default() -> Self {
        Self {
            octave: DEFAULT_OCTAVE,
            held: HashMap::new(),
        }
    }
}

impl KeyboardState {
    /// Octava actual.
    pub const fn octave(&self) -> u8 {
        self.octave
    }

    /// Traduce un evento de tecla. Las repeticiones automáticas deben filtrarse antes.
    pub fn on_key(&mut self, key: Key, pressed: bool) -> Option<KeyAction> {
        if pressed {
            self.on_press(key)
        } else {
            self.held.remove(&key).map(KeyAction::NoteOff)
        }
    }

    /// Baja una octava (si se puede) y devuelve la acción resultante.
    pub fn octave_down(&mut self) -> Option<KeyAction> {
        (self.octave > MIN_OCTAVE).then(|| {
            self.octave -= 1;
            KeyAction::Octave(self.octave)
        })
    }

    /// Sube una octava (si se puede) y devuelve la acción resultante.
    pub fn octave_up(&mut self) -> Option<KeyAction> {
        (self.octave < MAX_OCTAVE).then(|| {
            self.octave += 1;
            KeyAction::Octave(self.octave)
        })
    }

    /// Notas mantenidas desde el teclado del ordenador.
    pub fn held_notes(&self) -> impl Iterator<Item = Note> + '_ {
        self.held.values().copied()
    }

    fn on_press(&mut self, key: Key) -> Option<KeyAction> {
        match key {
            Key::Z => self.octave_down(),
            Key::X => self.octave_up(),
            _ if self.held.contains_key(&key) => None,
            _ => {
                let note = note_for(self.octave, semitone_for_key(key)?)?;
                self.held.insert(key, note);
                Some(KeyAction::NoteOn(note))
            }
        }
    }

    /// Olvida todas las teclas pulsadas (p. ej. al perder el foco).
    pub fn release_all(&mut self) {
        self.held.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(v: u8) -> Note {
        Note::new(v).unwrap()
    }

    #[test]
    fn a_is_c4_and_h_is_a4() {
        let mut k = KeyboardState::default();
        assert_eq!(k.on_key(Key::A, true), Some(KeyAction::NoteOn(n(60))));
        assert_eq!(k.on_key(Key::H, true), Some(KeyAction::NoteOn(n(69))));
    }

    #[test]
    fn release_uses_note_from_press_time() {
        let mut k = KeyboardState::default();
        k.on_key(Key::A, true);
        k.on_key(Key::X, true);
        assert_eq!(k.octave(), 5);
        assert_eq!(k.on_key(Key::A, false), Some(KeyAction::NoteOff(n(60))));
        assert_eq!(k.on_key(Key::A, true), Some(KeyAction::NoteOn(n(72))));
    }

    #[test]
    fn held_key_does_not_retrigger() {
        let mut k = KeyboardState::default();
        k.on_key(Key::A, true);
        assert_eq!(k.on_key(Key::A, true), None);
    }

    #[test]
    fn octave_is_bounded() {
        let mut k = KeyboardState::default();
        for _ in 0..20 {
            k.on_key(Key::Z, true);
        }
        assert_eq!(k.octave(), MIN_OCTAVE);
        for _ in 0..20 {
            k.on_key(Key::X, true);
        }
        assert_eq!(k.octave(), MAX_OCTAVE);
    }

    #[test]
    fn notes_outside_midi_range_are_ignored() {
        assert_eq!(note_for(9, 14), None);
        assert_eq!(note_for(9, 7), Some(n(127)));
        assert_eq!(note_for(0, 0), Some(n(12)));
    }

    #[test]
    fn unmapped_keys_and_releases() {
        let mut k = KeyboardState::default();
        assert_eq!(k.on_key(Key::Q, true), None);
        assert_eq!(k.on_key(Key::B, false), None);
        k.on_key(Key::A, true);
        k.release_all();
        assert_eq!(k.on_key(Key::A, false), None);
    }

    #[test]
    fn hints_are_the_inverse_of_the_key_mapping() {
        for semitone in 0..15 {
            let hint = key_hint(semitone).unwrap();
            let key = Key::from_name(hint).unwrap();
            assert_eq!(semitone_for_key(key), Some(semitone));
        }
        assert_eq!(key_hint(15), None);
    }
}
