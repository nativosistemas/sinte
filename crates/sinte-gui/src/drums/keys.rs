//! Teclado del ordenador en la caja de ritmos (FR-922, research R10): la fila central dispara
//! las 8 pistas y `espacio` hace PLAY/STOP. Usa teclas físicas, como Sinte.

use egui::Key;
use sinte_core::drums::Track;

/// Lo que hace una tecla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    /// Disparar una pista.
    Hit(Track),
    /// PLAY / STOP.
    TogglePlay,
}

/// Teclas de las pistas, en el orden de `Track::ALL`.
const TRACK_KEYS: [Key; 8] = [
    Key::A,
    Key::S,
    Key::D,
    Key::F,
    Key::G,
    Key::H,
    Key::J,
    Key::K,
];

/// Acción de una tecla física, si tiene.
pub fn action_for(key: Key) -> Option<KeyAction> {
    if key == Key::Space {
        return Some(KeyAction::TogglePlay);
    }
    TRACK_KEYS
        .iter()
        .position(|k| *k == key)
        .and_then(Track::from_index)
        .map(KeyAction::Hit)
}

/// Rótulo de la tecla de una pista (se muestra junto a su nombre).
pub fn key_label(track: Track) -> &'static str {
    TRACK_KEYS.get(track.index()).map_or("", |k| k.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn middle_row_triggers_the_tracks_in_order() {
        let keys = [
            Key::A,
            Key::S,
            Key::D,
            Key::F,
            Key::G,
            Key::H,
            Key::J,
            Key::K,
        ];
        for (key, track) in keys.into_iter().zip(Track::ALL) {
            assert_eq!(action_for(key), Some(KeyAction::Hit(track)));
            assert_eq!(key_label(track), key.name());
        }
        assert_eq!(action_for(Key::Space), Some(KeyAction::TogglePlay));
        assert_eq!(action_for(Key::L), None);
        assert_eq!(action_for(Key::Z), None);
    }
}
