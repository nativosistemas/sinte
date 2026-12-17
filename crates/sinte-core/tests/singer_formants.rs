//! Vocales de Sinte Voz (spec 022, SC-2202): F1 y F2 medidos con LPC dentro del ±10 % de la
//! tabla de research R5, con FORMANT 0 y sin vibrato.
#![allow(clippy::unwrap_used)]

mod common;
use common::singer::{formants, render_notes};
use sinte_core::singer::SingerParamId;

const TABLE: [(&str, f64, f64); 5] = [
    ("a", 830.0, 1350.0),
    ("e", 430.0, 2120.0),
    ("i", 290.0, 2295.0),
    ("o", 510.0, 860.0),
    ("u", 335.0, 720.0),
];

fn check(sr: u32) {
    let set = [
        (SingerParamId::Vibrato, 0.0),
        (SingerParamId::ReverbMix, 0.0),
    ];
    for (vowel, f1, f2) in TABLE {
        let x = render_notes(sr, &set, vowel, &[(48, 0.2, 1.5)], 2.0, 256);
        let (m1, m2) = formants(&x, sr, 0.6, 1.4);
        assert!(
            (m1 / f1 - 1.0).abs() < 0.10,
            "/{vowel}/ a {sr}: F1 {m1} (tabla {f1})"
        );
        assert!(
            (m2 / f2 - 1.0).abs() < 0.10,
            "/{vowel}/ a {sr}: F2 {m2} (tabla {f2})"
        );
    }
}

#[test]
fn vowels_match_the_table_at_48k() {
    check(48_000);
}

#[test]
fn vowels_match_the_table_at_44k1() {
    check(44_100);
}
