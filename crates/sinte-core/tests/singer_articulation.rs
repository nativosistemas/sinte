//! Articulación de las consonantes (calibración de la prueba de escucha, spec 022): la voz entra
//! de golpe tras una explosión y los formantes de la vocal ya van hacia la consonante siguiente.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;
use common::singer::syllables;
use sinte_core::singer::{Articulator, Phone, PhonePart, SungNote, VoiceFrame};
use sinte_core::{Note, SampleRate};

/// Los bloques de control de «ga to» (dos notas de 0,5 s).
fn frames(text: &str) -> Vec<(u64, VoiceFrame)> {
    let mut a = Articulator::new(SampleRate::for_render(48_000).unwrap());
    let sylls = syllables(text);
    for (i, start) in [12_000_u64, 36_000].iter().enumerate() {
        let note = Note::new(57).unwrap();
        a.schedule_on(
            SungNote {
                note,
                velocity: 100,
                syllable: sylls.get(i).copied(),
            },
            *start,
        );
        a.schedule_off(note, start + 24_000);
    }
    let mut out = Vec::new();
    while a.now() < 70_000 {
        let t = a.now();
        out.push((t, a.next_frame()));
    }
    out
}

#[test]
fn the_voice_starts_at_once_after_a_burst() {
    let f = frames("ga to");
    // Primer bloque de la vocal /o/ después de la explosión de /t/.
    let (start, _) = *f
        .iter()
        .find(|(_, v)| v.from == (Phone::T, PhonePart::Release) && v.to.0 == Phone::O)
        .unwrap();
    // A los 8 ms el nivel ya pasó del todo a la vocal; los formantes siguen en camino.
    let (_, later) = *f.iter().find(|(t, _)| *t >= start + 384).unwrap();
    assert!(later.level_blend >= 1.0, "nivel {}", later.level_blend);
    assert!(later.blend < 0.5, "formantes {}", later.blend);
}

#[test]
fn the_vowel_heads_for_the_next_consonant() {
    let f = frames("ga to");
    // Final de la /a/ antes de la oclusión de /t/: anticipación creciente hacia /t/.
    let before: Vec<&VoiceFrame> = f
        .iter()
        .map(|(_, v)| v)
        .filter(|v| v.to == (Phone::A, PhonePart::Steady) && v.next.0 == Phone::T)
        .collect();
    let last = before.iter().map(|v| v.anticipation).fold(0.0, f32::max);
    assert!(last > 0.5, "anticipación máxima {last}");
    // En medio de la vocal no hay anticipación.
    let middle = f
        .iter()
        .find(|(t, v)| *t > 24_000 && v.to.0 == Phone::A)
        .unwrap()
        .1;
    assert!(middle.anticipation.abs() < f32::EPSILON);
}
