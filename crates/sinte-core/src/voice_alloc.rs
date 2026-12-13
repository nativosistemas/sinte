//! Elección de voz compartida por los instrumentos polifónicos (research R11 de la spec 014).
//!
//! Sinte y el sampler eligen la voz para una nota nueva con la misma regla (FR-203): la que ya
//! suena con esa nota, una libre, la liberada más antigua o, en último caso, la más antigua.

use crate::events::Note;

/// Lo que la elección de voz necesita saber de una voz.
pub trait VoiceSlot {
    /// `true` si la voz no suena.
    fn is_idle(&self) -> bool;
    /// `true` si la nota sigue pulsada (no liberada).
    fn is_held(&self) -> bool;
    /// Nota asignada, si hay una.
    fn note(&self) -> Option<Note>;
    /// Orden de inicio: mayor = más reciente.
    fn age(&self) -> u64;
}

/// Voz para una nota nueva: la que ya suena con esa nota → una libre → la liberada más antigua →
/// la más antigua. `None` solo si `voices` está vacío. Apta para el hilo de audio.
pub fn pick<V: VoiceSlot>(voices: &[V], note: Note) -> Option<usize> {
    let slots = voices.iter().enumerate();
    let oldest = |(_, v): &(usize, &V)| v.age();
    slots
        .clone()
        .find(|(_, v)| !v.is_idle() && v.note() == Some(note))
        .or_else(|| slots.clone().find(|(_, v)| v.is_idle()))
        .or_else(|| {
            slots
                .clone()
                .filter(|(_, v)| !v.is_held())
                .min_by_key(oldest)
        })
        .or_else(|| slots.clone().min_by_key(oldest))
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy)]
    struct Slot {
        idle: bool,
        held: bool,
        note: Option<u8>,
        age: u64,
    }

    impl VoiceSlot for Slot {
        fn is_idle(&self) -> bool {
            self.idle
        }
        fn is_held(&self) -> bool {
            self.held
        }
        fn note(&self) -> Option<Note> {
            self.note.and_then(Note::new)
        }
        fn age(&self) -> u64 {
            self.age
        }
    }

    const IDLE: Slot = Slot {
        idle: true,
        held: false,
        note: None,
        age: 0,
    };

    fn held(note: u8, age: u64) -> Slot {
        Slot {
            idle: false,
            held: true,
            note: Some(note),
            age,
        }
    }

    fn released(note: u8, age: u64) -> Slot {
        Slot {
            idle: false,
            held: false,
            note: Some(note),
            age,
        }
    }

    fn n(value: u8) -> Note {
        Note::new(value).unwrap_or(Note::LOWEST)
    }

    /// Batería de caracterización: el índice es el que elegía `Engine::voice_for` antes del
    /// refactor (spec 014, T004).
    #[test]
    fn characterization_matches_previous_engine_choice() {
        let cases: Vec<(Vec<Slot>, u8, usize)> = vec![
            // Todas libres → la primera.
            (vec![IDLE; 8], 60, 0),
            // La misma nota ya suena → se reutiliza aunque haya libres.
            (
                vec![held(60, 1), held(62, 2), IDLE, IDLE, IDLE, IDLE, IDLE, IDLE],
                62,
                1,
            ),
            // La misma nota liberada (sonando su cola) → se reutiliza.
            (
                vec![
                    held(60, 1),
                    released(64, 2),
                    IDLE,
                    IDLE,
                    IDLE,
                    IDLE,
                    IDLE,
                    IDLE,
                ],
                64,
                1,
            ),
            // Nota nueva con libres → la primera libre.
            (
                vec![held(60, 1), held(62, 2), IDLE, IDLE, IDLE, IDLE, IDLE, IDLE],
                65,
                2,
            ),
            // Todas sostenidas → la más antigua.
            (
                (0..8u8).map(|i| held(40 + i, u64::from(8 - i))).collect(),
                90,
                7,
            ),
            // Mezcla con liberadas → la liberada más antigua, aunque haya sostenidas más viejas.
            (
                vec![
                    held(40, 1),
                    released(41, 5),
                    held(42, 2),
                    released(43, 3),
                    held(44, 6),
                    held(45, 7),
                    released(46, 8),
                    held(47, 9),
                ],
                90,
                3,
            ),
            // Empate de edad entre sostenidas → la de índice menor.
            (
                vec![held(40, 4), held(41, 4), held(42, 4), held(43, 4)],
                90,
                0,
            ),
        ];
        for (voices, note, expected) in cases {
            assert_eq!(
                pick(&voices, n(note)),
                Some(expected),
                "{voices:?} nota {note}"
            );
        }
    }

    #[test]
    fn empty_slice_gives_none() {
        let voices: [Slot; 0] = [];
        assert_eq!(pick(&voices, n(60)), None);
    }
}
