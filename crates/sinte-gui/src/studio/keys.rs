//! Atajos de teclado del estudio (research R6). Las teclas de nota las atiende el mapa de la
//! pista seleccionada (piano de Sinte o fila de Sinte Drums); estas son las del estudio.

use egui::{Key, Modifiers};

/// Acción del estudio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioKey {
    /// PLAY / STOP (`espacio`).
    TogglePlay,
    /// REC (`R`).
    ToggleRecord,
    /// Al compás 1 (`Inicio`).
    ReturnToStart,
    /// UNDO (`Ctrl`+`Z`).
    Undo,
    /// REDO (`Ctrl`+`Shift`+`Z` o `Ctrl`+`Y`).
    Redo,
    /// DUP (`Ctrl`+`D`).
    Duplicate,
    /// DEL (`Supr` / `Retroceso`).
    Delete,
}

/// Acción de una tecla. En la vista EDIT (`arrange == false`) el panel incrustado atiende sus
/// teclas y el estudio solo los atajos con `Ctrl`.
pub fn shortcut(key: Key, modifiers: Modifiers, arrange: bool) -> Option<StudioKey> {
    if modifiers.command {
        return match key {
            Key::Z if modifiers.shift => Some(StudioKey::Redo),
            Key::Z => Some(StudioKey::Undo),
            Key::Y => Some(StudioKey::Redo),
            Key::D => Some(StudioKey::Duplicate),
            _ => None,
        };
    }
    if !arrange {
        return None;
    }
    match key {
        Key::Space => Some(StudioKey::TogglePlay),
        Key::R => Some(StudioKey::ToggleRecord),
        Key::Home => Some(StudioKey::ReturnToStart),
        Key::Delete | Key::Backspace => Some(StudioKey::Delete),
        _ => None,
    }
}

/// `true` si la tecla es un atajo del estudio y no debe llegar al mapa de notas.
pub fn is_reserved(key: Key, modifiers: Modifiers) -> bool {
    shortcut(key, modifiers, true).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: Modifiers = Modifiers::COMMAND;

    #[test]
    fn arrange_keys() {
        let none = Modifiers::NONE;
        assert_eq!(
            shortcut(Key::Space, none, true),
            Some(StudioKey::TogglePlay)
        );
        assert_eq!(shortcut(Key::R, none, true), Some(StudioKey::ToggleRecord));
        assert_eq!(shortcut(Key::Delete, none, true), Some(StudioKey::Delete));
        assert_eq!(shortcut(Key::A, none, true), None, "tecla de nota");
        assert_eq!(
            shortcut(Key::Space, none, false),
            None,
            "en EDIT, espacio es del panel"
        );
    }

    #[test]
    fn command_shortcuts_work_in_both_views() {
        for arrange in [true, false] {
            assert_eq!(shortcut(Key::Z, CTRL, arrange), Some(StudioKey::Undo));
            assert_eq!(
                shortcut(Key::Z, CTRL | Modifiers::SHIFT, arrange),
                Some(StudioKey::Redo)
            );
            assert_eq!(shortcut(Key::D, CTRL, arrange), Some(StudioKey::Duplicate));
        }
        assert!(is_reserved(Key::R, Modifiers::NONE));
        assert!(!is_reserved(Key::S, Modifiers::NONE));
    }

    #[test]
    fn studio_keys_never_steal_note_keys() {
        let notes = [
            Key::A,
            Key::W,
            Key::S,
            Key::E,
            Key::D,
            Key::F,
            Key::T,
            Key::G,
            Key::Y,
            Key::H,
            Key::U,
            Key::J,
            Key::K,
            Key::O,
            Key::L,
            Key::Z,
            Key::X,
        ];
        for key in notes {
            assert!(!is_reserved(key, Modifiers::NONE), "{key:?}");
        }
    }
}
