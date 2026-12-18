//! Articulación de las consonantes (calibración de la prueba de escucha, spec 022): tras una
//! explosión el nivel se asienta antes que los formantes.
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
fn the_level_settles_before_the_formants_after_a_burst() {
    let f = frames("ga to");
    // Primer bloque de la vocal /o/ después de la explosión de /t/.
    let (start, _) = *f
        .iter()
        .find(|(_, v)| v.from == (Phone::T, PhonePart::Release) && v.to.0 == Phone::O)
        .unwrap();
    // A los 21 ms el nivel ya pasó del todo a la vocal; los formantes siguen en camino.
    let (_, later) = *f.iter().find(|(t, _)| *t >= start + 1024).unwrap();
    assert!(later.level_blend >= 1.0, "nivel {}", later.level_blend);
    assert!(later.blend < 0.7, "formantes {}", later.blend);
}
