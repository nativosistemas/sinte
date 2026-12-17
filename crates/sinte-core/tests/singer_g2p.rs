//! Fonemas de Sinte Voz (spec 022, Historia 2, SC-2203): la tabla de `fixtures/silabeo.tsv` en
//! los dos dialectos y el contexto de frase de contracts/lyric-syntax.md.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use sinte_core::singer::{Dialect, Lyric, SungSyllable, analyze};

const TABLE: &str = include_str!("fixtures/silabeo.tsv");

fn ipa(text: &str, dialect: Dialect) -> String {
    analyze(&Lyric::parse(text).unwrap())
        .unwrap()
        .syllables
        .iter()
        .map(|s| match s {
            SungSyllable::Syllable(s) => s.ipa(dialect),
            SungSyllable::Melisma => "~".to_owned(),
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

#[test]
fn every_word_is_transcribed_as_in_the_table() {
    let mut failures = Vec::new();
    for line in TABLE
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let row: Vec<&str> = line.split('\t').collect();
        for (dialect, expected) in [(Dialect::Neutro, row[2]), (Dialect::Rioplatense, row[3])] {
            let got = ipa(row[0], dialect);
            if got != expected {
                failures.push(format!(
                    "{} ({dialect:?}): esperado {expected}, obtenido {got}",
                    row[0]
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn voiced_stops_depend_on_the_phrase() {
    assert_eq!(ipa("la boca", Dialect::Neutro), "l a · β o · k a");
    assert_eq!(ipa("la, boca", Dialect::Neutro), "l a · b o · k a");
    assert_eq!(ipa("la\nboca", Dialect::Neutro), "l a · b o · k a");
    assert_eq!(ipa("un dedo", Dialect::Neutro), "u n · d e · ð o");
    assert_eq!(ipa("el dedo", Dialect::Neutro), "e l · d e · ð o");
}

#[test]
fn nasal_assimilation_crosses_words() {
    assert_eq!(ipa("un gato", Dialect::Neutro), "u ŋ · g a · t o");
    assert_eq!(ipa("el gato", Dialect::Neutro), "e l · ɣ a · t o");
    assert_eq!(ipa("son casas", Dialect::Neutro), "s o ŋ · k a · s a s");
}

#[test]
fn the_trill_follows_the_word_start() {
    assert_eq!(ipa("la rosa", Dialect::Neutro), "l a · r o · s a");
    assert_eq!(ipa("para", Dialect::Neutro), "p a · ɾ a");
}

#[test]
fn melismas_keep_the_context() {
    assert_eq!(ipa("a - boca", Dialect::Neutro), "a · ~ · β o · k a");
}

#[test]
fn rioplatense_yeismo_is_voiced() {
    assert_eq!(
        ipa("yo me llamo", Dialect::Rioplatense),
        "ʒ o · m e · ʒ a · m o"
    );
    assert_eq!(ipa("yo me llamo", Dialect::Neutro), "ʝ o · m e · ʝ a · m o");
}
