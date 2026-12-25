//! Sinte Voz (spec 022): voz cantada por síntesis de formantes.
//!
//! Dos capas (research R2): el texto y la articulación deciden qué fonema suena, a qué altura y
//! con qué intensidad; el motor de sonido (`VoiceBackend`) lo convierte en audio. El texto es
//! dominio puro: sin E/S ni audio.

pub mod articulator;
pub mod backend;
pub mod bank;
pub mod engine;
pub mod formant;
pub mod g2p;
pub mod glottal;
pub mod link;
pub mod lyric;
pub mod params;
pub mod phones;
pub mod shared;
pub mod syllable;
pub mod timing;

pub use articulator::{Articulator, SungNote};
pub use backend::{VoiceBackend, VoiceFrame};
pub use bank::{
    AliasScheme, BankParts, BankSender, DualBackend, EngineChoice, FragmentSpec, Mark, VoiceBank,
};
pub use engine::Singer;
pub use formant::FormantBackend;
pub use link::{LyricCommand, LyricLink, LyricSender, LyricSheet, lyric_link};
pub use lyric::{Lyric, LyricError, LyricWarning};
pub use params::{SingerParamId, SingerParams};
pub use phones::{Dialect, Phone, PhoneClass, PhonePart};
pub use shared::SingerShared;
pub use syllable::{SungSyllable, Syllable, syllabify};

use crate::constants::MAX_SYLLABLES;
use g2p::Context;
use lyric::Token;
use syllable::{SyllableBuildError, UnitText};

/// Palabra analizada, antes de unir sinalefas (para `sinte-voz phonemes`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyzedWord {
    /// Palabra normalizada (sin cortes).
    pub text: String,
    /// Sus sílabas.
    pub syllables: Vec<Syllable>,
}

/// Resultado de analizar una letra (data-model, «`LyricAnalysis`»).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LyricAnalysis {
    /// Sílabas y melismas en orden: una por nota.
    pub syllables: Vec<SungSyllable>,
    /// Palabras con sus sílabas.
    pub words: Vec<AnalyzedWord>,
    /// Avisos.
    pub warnings: Vec<LyricWarning>,
}

/// Pieza intermedia del análisis.
enum Item {
    Syllable {
        phones: Vec<Phone>,
        text: String,
        word: String,
    },
    Melisma,
    Join(usize),
}

/// Analiza la letra: sílabas, fonemas, melismas y sinalefas (contracts/lyric-syntax.md).
///
/// # Errors
/// [`LyricError`] si la letra no se puede cantar.
pub fn analyze(lyric: &Lyric) -> Result<LyricAnalysis, LyricError> {
    let mut warnings = Vec::new();
    let tokens = lyric::tokenize(lyric.as_str(), &mut warnings);
    let mut items: Vec<Item> = Vec::new();
    let mut words = Vec::new();
    let mut context = Context::default();
    let mut phrase_start = 0;
    for token in tokens {
        match token {
            Token::Word { text, position } => {
                let Some(word) = analyze_word(&text, position, &mut context, &mut warnings)? else {
                    continue;
                };
                for (phones, syllable_text) in word.syllables {
                    items.push(Item::Syllable {
                        phones,
                        text: syllable_text,
                        word: word.text.clone(),
                    });
                }
                if items.len() > MAX_SYLLABLES * 2 {
                    return Err(LyricError::TooManySyllables);
                }
                words.push(word.text);
            }
            Token::Melisma => items.push(Item::Melisma),
            Token::Join { position } => items.push(Item::Join(position)),
            Token::Break => {
                end_phrase(items.get_mut(phrase_start..).unwrap_or(&mut []));
                phrase_start = items.len();
                context = Context::default();
            }
        }
    }
    end_phrase(items.get_mut(phrase_start..).unwrap_or(&mut []));
    let syllables = join_items(&items)?;
    if syllables.len() > MAX_SYLLABLES {
        return Err(LyricError::TooManySyllables);
    }
    Ok(LyricAnalysis {
        words: word_view(&items, &words)?,
        syllables,
        warnings,
    })
}

/// Palabra con sus sílabas (fonemas y texto).
struct WordPhones {
    text: String,
    syllables: Vec<(Vec<Phone>, String)>,
}

/// Silabea y transcribe una palabra. `None` si no tiene vocal (se avisa).
fn analyze_word(
    text: &str,
    position: usize,
    context: &mut Context,
    warnings: &mut Vec<LyricWarning>,
) -> Result<Option<WordPhones>, LyricError> {
    let plain: String = text.chars().filter(|c| *c != '/').collect();
    let mut all_units: Vec<UnitText> = Vec::new();
    let mut ranges = Vec::new();
    if text.contains('/') {
        for part in text.split('/').filter(|p| !p.is_empty()) {
            let chars: Vec<char> = part.chars().collect();
            let units = syllable::units(&chars);
            if !units.iter().any(|u| u.unit.is_vowel()) {
                return Err(LyricError::BadCut { word: plain });
            }
            let start = all_units.len();
            all_units.extend(units);
            ranges.push((start, all_units.len()));
        }
    } else {
        let chars: Vec<char> = plain.chars().collect();
        all_units = syllable::units(&chars);
        ranges = syllable::syllable_ranges(&all_units);
    }
    if ranges.is_empty() {
        warnings.push(LyricWarning::IgnoredWord {
            word: plain,
            position,
        });
        return Ok(None);
    }
    let phones = g2p::word_phones(&plain, &all_units, &ranges, context);
    let syllables = phones
        .into_iter()
        .zip(&ranges)
        .map(|(p, &(from, to))| {
            let text = all_units
                .get(from..to)
                .unwrap_or(&[])
                .iter()
                .map(|u| u.text.as_str())
                .collect();
            (p, text)
        })
        .collect();
    Ok(Some(WordPhones {
        text: plain,
        syllables,
    }))
}

/// Cierra una frase: asimila las nasales a través de las palabras.
fn end_phrase(items: &mut [Item]) {
    g2p::assimilate_nasals(items.iter_mut().filter_map(|item| match item {
        Item::Syllable { phones, .. } => Some(phones),
        _ => None,
    }));
}

fn build(phones: &[Phone], text: &str, word: &str) -> Result<Syllable, LyricError> {
    Syllable::new(phones, text).map_err(|e| match e {
        SyllableBuildError::TooLong | SyllableBuildError::NoVowel => LyricError::SyllableTooLong {
            word: word.to_owned(),
        },
    })
}

/// Une las sinalefas y construye las sílabas finales.
fn join_items(items: &[Item]) -> Result<Vec<SungSyllable>, LyricError> {
    let mut out: Vec<SungSyllable> = Vec::with_capacity(items.len());
    let mut pending: Option<(Vec<Phone>, String, String)> = None;
    let mut join: Option<usize> = None;
    for item in items {
        match item {
            Item::Syllable { phones, text, word } => {
                let current = match (join.take(), pending.take()) {
                    (Some(position), Some((prev, prev_text, prev_word))) => {
                        let can_join = prev.last().is_some_and(|p| p.class().is_vocalic())
                            && phones.first().is_some_and(|p| p.class().is_vocalic());
                        if !can_join {
                            return Err(LyricError::BadJoin { position });
                        }
                        let merged = g2p::join_nucleus(&prev, phones);
                        (
                            merged,
                            format!("{prev_text}_{text}"),
                            format!("{prev_word} {word}"),
                        )
                    }
                    (Some(position), None) => return Err(LyricError::BadJoin { position }),
                    (None, previous) => {
                        if let Some((p, t, w)) = previous {
                            out.push(SungSyllable::Syllable(build(&p, &t, &w)?));
                        }
                        (phones.clone(), text.clone(), word.clone())
                    }
                };
                pending = Some(current);
            }
            Item::Melisma => {
                if let Some(position) = join {
                    return Err(LyricError::BadJoin { position });
                }
                if let Some((p, t, w)) = pending.take() {
                    out.push(SungSyllable::Syllable(build(&p, &t, &w)?));
                }
                out.push(SungSyllable::Melisma);
            }
            Item::Join(position) => {
                if pending.is_none() || join.is_some() {
                    return Err(LyricError::BadJoin {
                        position: *position,
                    });
                }
                join = Some(*position);
            }
        }
    }
    if let Some(position) = join {
        return Err(LyricError::BadJoin { position });
    }
    if let Some((p, t, w)) = pending {
        out.push(SungSyllable::Syllable(build(&p, &t, &w)?));
    }
    Ok(out)
}

/// Palabras con sus sílabas, sin unir sinalefas.
fn word_view(items: &[Item], words: &[String]) -> Result<Vec<AnalyzedWord>, LyricError> {
    let mut out: Vec<AnalyzedWord> = words
        .iter()
        .map(|w| AnalyzedWord {
            text: w.clone(),
            syllables: Vec::new(),
        })
        .collect();
    let mut index = 0;
    let mut current: Option<&str> = None;
    for item in items {
        let Item::Syllable { phones, text, word } = item else {
            current = None;
            continue;
        };
        if current.is_some_and(|c| c != word) {
            index += 1;
        }
        current = Some(word);
        if let Some(slot) = out.get_mut(index) {
            slot.syllables.push(build(phones, text, word)?);
        }
    }
    Ok(out)
}

/// Reparto de la letra sobre notas (data-model, «Cambios en el Studio»).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Assignment {
    /// Sílaba de cada nota, en el orden en que se pasaron las notas (`None` = canta VOWEL).
    pub syllables: Vec<Option<SungSyllable>>,
    /// Sílabas que sobraron.
    pub unsung: usize,
}

/// Reparte las sílabas sobre las notas `(inicio, altura)`: en orden de inicio y, en empate, la
/// más aguda primero (la que suena con prioridad a la última nota).
pub fn assign(analysis: &LyricAnalysis, notes: &[(u64, u8)]) -> Assignment {
    let mut order: Vec<usize> = (0..notes.len()).collect();
    order.sort_by_key(|&i| {
        notes
            .get(i)
            .map_or((u64::MAX, 0), |&(start, pitch)| (start, u8::MAX - pitch))
    });
    let mut syllables = vec![None; notes.len()];
    for (k, &i) in order.iter().enumerate() {
        if let Some(slot) = syllables.get_mut(i) {
            *slot = analysis.syllables.get(k).copied();
        }
    }
    Assignment {
        syllables,
        unsung: analysis.syllables.len().saturating_sub(notes.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sung(text: &str, dialect: Dialect) -> Vec<String> {
        let analysis = analyze(&Lyric::parse(text).unwrap()).unwrap();
        analysis
            .syllables
            .iter()
            .map(|s| match s {
                SungSyllable::Syllable(s) => s.ipa(dialect),
                SungSyllable::Melisma => "~".into(),
            })
            .collect()
    }

    #[test]
    fn phrase_context_crosses_words() {
        assert_eq!(sung("un gato", Dialect::Neutro), ["u ŋ", "g a", "t o"]);
        assert_eq!(sung("el gato", Dialect::Neutro), ["e l", "ɣ a", "t o"]);
        assert_eq!(
            sung("la boca, boca", Dialect::Neutro),
            ["l a", "β o", "k a", "b o", "k a"]
        );
    }

    #[test]
    fn melisma_and_sinalefa() {
        assert_eq!(sung("a - - mor", Dialect::Neutro), ["a", "~", "~", "m o ɾ"]);
        assert_eq!(sung("la_a-mo", Dialect::Neutro), ["l a a", "m o"]);
        assert_eq!(sung("mi_al-ma", Dialect::Neutro), ["m j a l", "m a"]);
    }

    #[test]
    fn dialect_changes_only_the_yeismo() {
        assert_eq!(
            sung("yo me llamo", Dialect::Rioplatense),
            ["ʒ o", "m e", "ʒ a", "m o"]
        );
        assert_eq!(
            sung("yo me llamo", Dialect::Neutro),
            ["ʝ o", "m e", "ʝ a", "m o"]
        );
    }

    #[test]
    fn bad_joins_and_cuts_are_errors() {
        let err = |t: &str| analyze(&Lyric::parse(t).unwrap()).unwrap_err();
        assert_eq!(err("_la"), LyricError::BadJoin { position: 1 });
        assert_eq!(err("la_"), LyricError::BadJoin { position: 3 });
        assert_eq!(err("sol_es"), LyricError::BadJoin { position: 4 });
        assert_eq!(
            err("pa/st/a"),
            LyricError::BadCut {
                word: "pasta".into()
            }
        );
    }

    #[test]
    fn words_without_vowels_are_ignored_with_a_warning() {
        let analysis = analyze(&Lyric::parse("pst hola").unwrap()).unwrap();
        assert_eq!(analysis.syllables.len(), 2);
        assert_eq!(
            analysis.warnings,
            vec![LyricWarning::IgnoredWord {
                word: "pst".into(),
                position: 1
            }]
        );
        assert_eq!(analysis.words.len(), 1);
    }

    #[test]
    fn syllables_are_assigned_in_time_order() {
        let analysis = analyze(&Lyric::parse("do re mi fa").unwrap()).unwrap();
        let a = assign(&analysis, &[(960, 62), (0, 60), (1920, 64)]);
        let text = |s: &Option<SungSyllable>| match s {
            Some(SungSyllable::Syllable(s)) => s.text().to_owned(),
            _ => String::new(),
        };
        let texts: Vec<String> = a.syllables.iter().map(text).collect();
        assert_eq!(texts, ["re", "do", "mi"]);
        assert_eq!(a.unsung, 1);
        let b = assign(&analysis, &[(0, 60), (0, 67)]);
        assert_eq!(text(&b.syllables[1]), "do");
        let few = analyze(&Lyric::parse("la").unwrap()).unwrap();
        let c = assign(&few, &[(0, 60), (10, 60)]);
        assert_eq!(c.syllables[1], None);
        assert_eq!(c.unsung, 0);
    }

    #[test]
    fn too_many_syllables() {
        // «aaa…» es una cadena de hiatos: una sílaba por letra.
        let text = "a".repeat(MAX_SYLLABLES + 1);
        assert_eq!(
            analyze(&Lyric::parse(&text).unwrap()),
            Err(LyricError::TooManySyllables)
        );
        let text = "a".repeat(MAX_SYLLABLES);
        assert_eq!(
            analyze(&Lyric::parse(&text).unwrap())
                .unwrap()
                .syllables
                .len(),
            MAX_SYLLABLES
        );
    }
}
