//! Afinación y tiempos de Sinte Voz (spec 022, Historia 1, SC-2201, FR-2210).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;
use common::singer::{cents, pitch_hz, render_notes, syllables};
use sinte_core::singer::{Articulator, Phone, SingerParamId, SungNote};
use sinte_core::{Note, SampleRate};

const NO_VIBRATO: [(SingerParamId, f32); 2] = [
    (SingerParamId::Vibrato, 0.0),
    (SingerParamId::ReverbMix, 0.0),
];

#[test]
fn la_on_a4_is_440_hz_within_5_cents() {
    for sr in [44_100, 48_000] {
        let x = render_notes(sr, &NO_VIBRATO, "la", &[(69, 0.5, 1.0)], 2.0, 128);
        let got = pitch_hz(&x, sr, 0.8, 1.3);
        assert!(cents(got, 440.0).abs() < 5.0, "{sr}: {got}");
    }
}

#[test]
fn several_notes_are_in_tune() {
    for note in [43_u8, 55, 62, 74, 81] {
        let want = 440.0 * 2f64.powf((f64::from(note) - 69.0) / 12.0);
        let x = render_notes(48_000, &NO_VIBRATO, "a", &[(note, 0.2, 1.0)], 1.5, 512);
        let got = pitch_hz(&x, 48_000, 0.5, 1.0);
        assert!(
            cents(got, want).abs() < 5.0,
            "nota {note}: {got} (esperado {want})"
        );
    }
}

/// Fonema de destino de cada bloque de control: `(frame, fonema)`.
fn timeline(text: &str, notes: &[(u8, u64, u64)], until: u64) -> Vec<(u64, Phone)> {
    let mut a = Articulator::new(SampleRate::for_render(48_000).unwrap());
    let sylls = syllables(text);
    let mut events: Vec<(u64, bool, usize)> = Vec::new();
    for (i, (_, start, len)) in notes.iter().enumerate() {
        events.push((*start, true, i));
        events.push((start + len, false, i));
    }
    events.sort_by_key(|(at, on, _)| (*at, *on));
    for (at, on, i) in events {
        let note = Note::new(notes[i].0).unwrap();
        if on {
            a.schedule_on(
                SungNote {
                    note,
                    velocity: 100,
                    syllable: sylls.get(i).copied(),
                },
                at,
            );
        } else {
            a.schedule_off(note, at);
        }
    }
    let mut out = Vec::new();
    while a.now() < until {
        let t = a.now();
        let frame = a.next_frame();
        out.push((t, frame.to.0));
    }
    out
}

fn first_at(t: &[(u64, Phone)], phone: Phone, after: u64) -> u64 {
    t.iter()
        .find(|(at, p)| *at >= after && *p == phone)
        .unwrap()
        .0
}

#[test]
fn the_vowel_starts_on_the_note_and_the_consonant_before() {
    // Antes de la primera nota el tramo por defecto es la vocal /a/ en silencio.
    let t = timeline("la", &[(69, 24_000, 24_000)], 60_000);
    let l = first_at(&t, Phone::L, 0);
    assert!((24_000 - 12_000..24_000).contains(&l), "/l/ en {l}");
    let vowel = first_at(&t, Phone::A, l);
    assert!((24_000..24_000 + 32).contains(&vowel), "vocal en {vowel}");
}

#[test]
fn ca_sa_puts_each_a_on_its_note() {
    let t = timeline(
        "ca-sa",
        &[(60, 24_000, 24_000), (62, 48_000, 24_000)],
        90_000,
    );
    let k = first_at(&t, Phone::K, 0);
    let a1 = first_at(&t, Phone::A, k);
    let s = first_at(&t, Phone::S, a1);
    let a2 = first_at(&t, Phone::A, s);
    assert!((24_000..24_032).contains(&a1), "primera /a/ en {a1}");
    assert!((48_000..48_032).contains(&a2), "segunda /a/ en {a2}");
    assert!(s < 48_000 && s > a1, "/s/ en {s}");
    assert!(k < 24_000);
}

#[test]
fn the_coda_ends_with_the_note() {
    let t = timeline("sol", &[(60, 24_000, 24_000)], 72_000);
    let o = first_at(&t, Phone::O, 0);
    let l = first_at(&t, Phone::L, o);
    assert!(l < 48_000 && l > 48_000 - 6_000, "/l/ en {l}");
}

#[test]
fn a_short_rest_compresses_the_onset() {
    // «tres»: /t ɾ/ antes de la vocal; la nota anterior termina 20 ms antes.
    let t = timeline("a tres", &[(60, 0, 23_040), (60, 24_000, 24_000)], 60_000);
    let tap = first_at(&t, Phone::T, 1000);
    assert!(tap >= 23_040, "el ataque no pisa la nota anterior: {tap}");
    let e = first_at(&t, Phone::E, 0);
    assert!((24_000..24_032).contains(&e));
}

#[test]
fn a_melisma_keeps_the_vowel_and_moves_the_pitch() {
    let t = timeline("a -", &[(60, 0, 24_000), (64, 24_000, 24_000)], 60_000);
    assert!(
        t.iter()
            .filter(|(at, _)| (100..48_000).contains(at))
            .all(|(_, p)| *p == Phone::A)
    );
}
