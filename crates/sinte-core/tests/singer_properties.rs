//! Propiedades de Sinte Voz (spec 022): el análisis de la letra nunca entra en pánico ni pasa sus
//! límites (T012); el motor da salida finita y acotada (T023).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use proptest::prelude::*;
use sinte_core::constants::{MAX_PHONES_PER_SYLLABLE, MAX_SYLLABLES};
use sinte_core::singer::{Lyric, SungSyllable, analyze};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn any_text_is_analyzed_within_limits(text in "\\PC{0,5000}") {
        if let Ok(lyric) = Lyric::parse(&text)
            && let Ok(analysis) = analyze(&lyric)
        {
            prop_assert!(analysis.syllables.len() <= MAX_SYLLABLES);
            for s in &analysis.syllables {
                if let SungSyllable::Syllable(s) = s {
                    prop_assert!(!s.phones().is_empty());
                    prop_assert!(s.phones().len() <= MAX_PHONES_PER_SYLLABLE);
                    prop_assert!(!s.nucleus().is_empty());
                }
            }
        }
    }

    #[test]
    fn spanish_like_text_is_analyzed(text in "[a-zñáéíóúü ,.\\-_/\n]{1,400}") {
        if let Ok(lyric) = Lyric::parse(&text) {
            let _ = analyze(&lyric);
        }
    }
}

mod common;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// SC-2206: salida finita y acotada con cualquier combinación de parámetros, letras y notas.
    #[test]
    fn output_is_finite_and_bounded(
        values in proptest::collection::vec(0.0_f32..1.0, 23),
        text in "[a-zñáéíóú \\-_]{1,40}",
        notes in proptest::collection::vec((30_u8..96, 0.0_f64..0.8, 0.01_f64..0.4), 1..6),
    ) {
        use sinte_core::singer::{SingerParamId, Lyric, analyze};
        let set: Vec<(SingerParamId, f32)> = SingerParamId::ALL
            .iter()
            .zip(&values)
            .map(|(id, v)| {
                let spec = id.spec();
                (*id, spec.min + (spec.max - spec.min) * v)
            })
            .collect();
        let text = match Lyric::parse(&text).ok().map(|l| analyze(&l)) {
            Some(Ok(_)) => text,
            _ => String::new(),
        };
        let x = common::singer::render_notes(48_000, &set, &text, &notes, 1.4, 333);
        prop_assert!(x.iter().all(|v| v.is_finite() && (-1.0..=1.0).contains(v)));
    }
}
