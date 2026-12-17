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
