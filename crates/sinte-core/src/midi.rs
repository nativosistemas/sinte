//! Parseo de mensajes MIDI crudos: función pura que valida cada byte (Principio III).
//! La comparten la entrada MIDI en vivo (`sinte-audio`) y el plugin (`sinte-plugin`).

use crate::events::{Note, NoteEvent};

const STATUS_NOTE_OFF: u8 = 0x80;
const STATUS_NOTE_ON: u8 = 0x90;
const STATUS_CONTROL_CHANGE: u8 = 0xB0;
const CC_ALL_SOUND_OFF: u8 = 120;
const CC_ALL_NOTES_OFF: u8 = 123;
const DATA_BYTE_LIMIT: u8 = 0x80;

/// Convierte un mensaje MIDI crudo en un evento de nota. Devuelve `None` para mensajes
/// no soportados o mal formados (bytes de datos ≥ 0x80, longitud insuficiente).
pub fn parse_midi(message: &[u8]) -> Option<NoteEvent> {
    let (&status, data) = message.split_first()?;
    let [d1, d2, ..] = *data else { return None };
    if status < DATA_BYTE_LIMIT || d1 >= DATA_BYTE_LIMIT || d2 >= DATA_BYTE_LIMIT {
        return None;
    }
    match status & 0xF0 {
        STATUS_NOTE_ON => Some(NoteEvent::note_on(Note::new(d1)?, d2)),
        STATUS_NOTE_OFF => Some(NoteEvent::NoteOff {
            note: Note::new(d1)?,
        }),
        STATUS_CONTROL_CHANGE if d1 == CC_ALL_NOTES_OFF || d1 == CC_ALL_SOUND_OFF => {
            Some(NoteEvent::AllNotesOff)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(v: u8) -> Note {
        Note::new(v).unwrap()
    }

    #[test]
    fn note_on_any_channel() {
        assert_eq!(
            parse_midi(&[0x90, 69, 100]),
            Some(NoteEvent::NoteOn {
                note: note(69),
                velocity: 100
            })
        );
        assert_eq!(
            parse_midi(&[0x9F, 60, 1]),
            Some(NoteEvent::NoteOn {
                note: note(60),
                velocity: 1
            })
        );
    }

    #[test]
    fn note_on_velocity_zero_is_off() {
        assert_eq!(
            parse_midi(&[0x90, 69, 0]),
            Some(NoteEvent::NoteOff { note: note(69) })
        );
    }

    #[test]
    fn note_off() {
        assert_eq!(
            parse_midi(&[0x80, 69, 64]),
            Some(NoteEvent::NoteOff { note: note(69) })
        );
    }

    #[test]
    fn panic_controllers() {
        assert_eq!(parse_midi(&[0xB0, 123, 0]), Some(NoteEvent::AllNotesOff));
        assert_eq!(parse_midi(&[0xB3, 120, 0]), Some(NoteEvent::AllNotesOff));
        assert_eq!(parse_midi(&[0xB0, 7, 100]), None);
    }

    #[test]
    fn rejects_malformed() {
        assert_eq!(parse_midi(&[]), None);
        assert_eq!(parse_midi(&[0x90]), None);
        assert_eq!(parse_midi(&[0x90, 60]), None);
        assert_eq!(parse_midi(&[0x40, 60, 60]), None, "sin byte de estado");
        assert_eq!(
            parse_midi(&[0x90, 0x80, 60]),
            None,
            "byte de datos inválido"
        );
        assert_eq!(parse_midi(&[0x90, 60, 0xFF]), None);
        assert_eq!(parse_midi(&[0xE0, 0, 64]), None, "pitch bend no soportado");
    }
}
