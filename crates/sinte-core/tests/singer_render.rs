//! Render de Sinte Voz (spec 022, Historia 1, SC-2205, Edge Cases).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;
use common::singer::{cents, pitch_hz, render_notes};
use sinte_core::singer::SingerParamId;

const SONG: [(u8, f64, f64); 4] = [
    (67, 0.1, 0.4),
    (72, 0.5, 0.5),
    (71, 1.0, 0.25),
    (69, 1.25, 0.5),
];

#[test]
fn renders_are_bit_identical() {
    let a = render_notes(48_000, &[], "can-ta y no", &SONG, 2.5, 512);
    let b = render_notes(48_000, &[], "can-ta y no", &SONG, 2.5, 512);
    assert_eq!(a, b);
    assert!(a.iter().any(|x| x.abs() > 0.01));
}

#[test]
fn block_size_does_not_change_the_result() {
    let reference = render_notes(48_000, &[], "can-ta y no", &SONG, 2.5, 4096);
    for block in [1, 37, 128, 1000] {
        let other = render_notes(48_000, &[], "can-ta y no", &SONG, 2.5, block);
        assert_eq!(other, reference, "bloques de {block}");
    }
}

#[test]
fn overlapping_notes_are_monophonic() {
    let set = [
        (SingerParamId::Vibrato, 0.0),
        (SingerParamId::Portamento, 0.0),
    ];
    let x = render_notes(
        48_000,
        &set,
        "a e",
        &[(60, 0.2, 1.0), (64, 0.6, 1.0)],
        2.0,
        256,
    );
    let got = pitch_hz(&x, 48_000, 0.9, 1.4);
    let want = 440.0 * 2f64.powf((64.0 - 69.0) / 12.0);
    assert!(cents(got, want).abs() < 5.0, "{got}");
}

#[test]
fn the_voice_stops_after_the_release() {
    let x = render_notes(
        48_000,
        &[(SingerParamId::ReverbMix, 0.0)],
        "la",
        &[(60, 0.1, 0.3)],
        1.5,
        256,
    );
    assert!(x[x.len() - 4800..].iter().all(|v| v.abs() < 1e-4));
}
