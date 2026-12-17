//! Silabeo de Sinte Voz (spec 022, Historia 2, SC-2203): la tabla de `fixtures/silabeo.tsv` y
//! los signos de contracts/lyric-syntax.md.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use sinte_core::constants::MAX_SYLLABLES;
use sinte_core::singer::{
    Dialect, Lyric, LyricError, LyricWarning, SungSyllable, analyze, syllabify,
};

const TABLE: &str = include_str!("fixtures/silabeo.tsv");

fn rows() -> impl Iterator<Item = Vec<&'static str>> {
    TABLE
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| l.split('\t').collect())
}

#[test]
fn the_table_has_at_least_200_words() {
    assert!(rows().count() >= 200);
    assert!(rows().all(|r| r.len() == 4));
}

#[test]
fn every_word_is_syllabified_as_in_the_table() {
    let mut failures = Vec::new();
    for row in rows() {
        let got = syllabify(row[0]).join("·");
        if got != row[1] {
            failures.push(format!("{}: esperado {}, obtenido {got}", row[0], row[1]));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn sung(text: &str) -> Vec<String> {
    analyze(&Lyric::parse(text).unwrap())
        .unwrap()
        .syllables
        .iter()
        .map(|s| match s {
            SungSyllable::Syllable(s) => s.text().to_owned(),
            SungSyllable::Melisma => "-".to_owned(),
        })
        .collect()
}

#[test]
fn a_loose_dash_is_a_melisma() {
    assert_eq!(sung("a - - mor"), ["a", "-", "-", "mor"]);
}

#[test]
fn a_dash_or_slash_inside_a_word_is_a_manual_cut() {
    assert_eq!(sung("ca-sa"), ["ca", "sa"]);
    assert_eq!(sung("ma/ri/po/sa"), ["ma", "ri", "po", "sa"]);
    assert_eq!(sung("gu/i/on"), ["gu", "i", "on"]);
}

#[test]
fn an_underscore_joins_two_syllables() {
    assert_eq!(sung("la_a-mo"), ["la_a", "mo"]);
    assert_eq!(sung("que_es-te"), ["que_es", "te"]);
}

#[test]
fn punctuation_is_ignored_without_warning() {
    let analysis = analyze(&Lyric::parse("¡Ay, ay! «canta» (y no) llores.").unwrap()).unwrap();
    assert!(analysis.warnings.is_empty());
    assert_eq!(analysis.syllables.len(), 8);
}

#[test]
fn unknown_characters_are_dropped_with_their_position() {
    let analysis = analyze(&Lyric::parse("can#ta ça").unwrap()).unwrap();
    assert_eq!(
        analysis.warnings,
        vec![
            LyricWarning::IgnoredChar {
                ch: '#',
                position: 4
            },
            LyricWarning::IgnoredChar {
                ch: 'ç',
                position: 8
            },
        ]
    );
    assert_eq!(sung("can#ta"), ["can", "ta"]);
}

#[test]
fn errors_of_the_signs() {
    let err = |t: &str| analyze(&Lyric::parse(t).unwrap()).unwrap_err();
    assert_eq!(err("sol_es"), LyricError::BadJoin { position: 4 });
    assert_eq!(
        err("pa/st/a"),
        LyricError::BadCut {
            word: "pasta".into()
        }
    );
    let many = "a".repeat(MAX_SYLLABLES + 1);
    assert_eq!(err(&many), LyricError::TooManySyllables);
}

#[test]
fn messages_are_in_spanish() {
    assert_eq!(LyricError::Empty.to_string(), "La letra está vacía.");
    assert_eq!(
        LyricWarning::UnsungSyllables { count: 3 }.to_string(),
        "3 sílabas quedaron sin nota."
    );
    assert_eq!(Dialect::default(), Dialect::Rioplatense);
}
