//! De letras a fonemas por reglas (data-model, «Reglas de G2P»; contracts/lyric-syntax.md, «G2P»).
//!
//! Trabaja por frase: el contexto de las oclusivas sonoras (inicio de frase o tras nasal) y de
//! la /r/ sigue entre palabras, y la asimilación de la nasal ([ŋ]) mira el fonema siguiente.

use super::phones::Phone;
use super::syllable::{Cons, Unit, UnitText};

/// Palabras en las que la *x* suena /x/ (lista cerrada).
const X_AS_JOTA: [&str; 6] = [
    "méxico", "mexicano", "mexicana", "oaxaca", "texas", "xavier",
];

/// Estado del contexto dentro de una frase.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Context {
    /// Último fonema emitido en la frase (`None` = inicio de frase).
    pub(crate) previous: Option<Phone>,
}

/// Fonemas de una palabra, por sílaba. `ranges` son los rangos de unidades de cada sílaba.
pub(crate) fn word_phones(
    word: &str,
    units: &[UnitText],
    ranges: &[(usize, usize)],
    context: &mut Context,
) -> Vec<Vec<Phone>> {
    let x_as_jota = X_AS_JOTA.contains(&word);
    let mut out = Vec::with_capacity(ranges.len());
    for &(from, to) in ranges {
        let mut phones = Vec::with_capacity(to.saturating_sub(from) + 1);
        for i in from..to {
            let Some(unit) = units.get(i).map(|u| u.unit) else {
                continue;
            };
            let prev_unit = i.checked_sub(1).and_then(|p| units.get(p)).map(|u| u.unit);
            let next_unit = units.get(i + 1).map(|u| u.unit);
            unit_phones(unit, prev_unit, next_unit, x_as_jota, context, &mut phones);
        }
        mark_glides(&mut phones, units.get(from..to).unwrap_or(&[]));
        out.push(phones);
    }
    out
}

/// Fonemas de una unidad.
fn unit_phones(
    unit: Unit,
    prev: Option<Unit>,
    next: Option<Unit>,
    x_as_jota: bool,
    context: &mut Context,
    out: &mut Vec<Phone>,
) {
    let mut emit = |phone: Phone, context: &mut Context| {
        out.push(phone);
        context.previous = Some(phone);
    };
    let after_nasal_or_start = context.previous.is_none_or(Phone::is_nasal);
    let front_next = next.is_some_and(Unit::is_front_vowel);
    let phone = match unit {
        Unit::Silent => return,
        Unit::Vowel { base, .. } => vowel_phone(base),
        Unit::Cons(c) => match c {
            Cons::B | Cons::V if after_nasal_or_start => Phone::B,
            Cons::B | Cons::V => Phone::BetaA,
            Cons::D if after_nasal_or_start || context.previous == Some(Phone::L) => Phone::D,
            Cons::D => Phone::DeltaA,
            Cons::G if front_next => Phone::X,
            Cons::G | Cons::Gu if after_nasal_or_start => Phone::G,
            Cons::G | Cons::Gu => Phone::GammaA,
            Cons::C if front_next => Phone::S,
            Cons::C | Cons::K | Cons::Q => Phone::K,
            Cons::Ch => Phone::Ch,
            Cons::F => Phone::F,
            Cons::J => Phone::X,
            Cons::L => Phone::L,
            Cons::Ll | Cons::Y => Phone::Yeismo,
            Cons::M => Phone::M,
            Cons::N => Phone::N,
            Cons::Ny => Phone::Ny,
            Cons::P => Phone::P,
            Cons::R if starts_trill(prev) => Phone::Trill,
            Cons::R => Phone::Tap,
            Cons::Rr => Phone::Trill,
            Cons::S | Cons::Z => Phone::S,
            Cons::T => Phone::T,
            Cons::W => Phone::W,
            Cons::X if x_as_jota => Phone::X,
            Cons::X => {
                emit(Phone::K, context);
                Phone::S
            }
        },
    };
    emit(phone, context);
}

/// /r/ múltiple a principio de palabra y tras *l n s*.
const fn starts_trill(prev: Option<Unit>) -> bool {
    matches!(prev, None | Some(Unit::Cons(Cons::L | Cons::N | Cons::S)))
}

const fn vowel_phone(base: char) -> Phone {
    match base {
        'a' => Phone::A,
        'e' => Phone::E,
        'i' => Phone::I,
        'o' => Phone::O,
        _ => Phone::U,
    }
}

/// Dentro del núcleo, las *i/u* débiles junto a una vocal fuerte pasan a semivocal; si todas
/// son débiles (*ui*, *iu*), todas menos la última.
fn mark_glides(phones: &mut [Phone], units: &[UnitText]) {
    let vowels: Vec<Unit> = units
        .iter()
        .map(|u| u.unit)
        .filter(|u| u.is_vowel())
        .collect();
    let any_strong = vowels.iter().any(|u| u.is_strong());
    let count = vowels.len();
    let vowel_phones = phones.iter_mut().filter(|p| p.is_vowel());
    for (k, (phone, unit)) in vowel_phones.zip(&vowels).enumerate() {
        let weak = !unit.is_strong();
        if weak && (any_strong || k + 1 < count) {
            *phone = match *phone {
                Phone::I => Phone::J,
                Phone::U => Phone::W,
                other => other,
            };
        }
    }
}

/// Asimilación de la nasal: /n/ ante /k g ɣ x/ es [ŋ]. Se aplica a toda la frase.
pub(crate) fn assimilate_nasals<'a>(phrase: impl Iterator<Item = &'a mut Vec<Phone>>) {
    let mut flat: Vec<&mut Phone> = phrase.flat_map(|s| s.iter_mut()).collect();
    for i in 0..flat.len() {
        let next_is_velar = flat
            .get(i + 1)
            .is_some_and(|p| matches!(**p, Phone::K | Phone::G | Phone::GammaA | Phone::X));
        if next_is_velar
            && let Some(p) = flat.get_mut(i)
            && **p == Phone::N
        {
            **p = Phone::Ng;
        }
    }
}

/// Si la sílaba siguiente a una sinalefa junta dos vocales, la primera débil pasa a semivocal.
pub(crate) fn join_nucleus(first: &[Phone], second: &[Phone]) -> Vec<Phone> {
    let mut joined: Vec<Phone> = first.iter().chain(second).copied().collect();
    let strong = |p: &Phone| matches!(p, Phone::A | Phone::E | Phone::O);
    let any_strong = joined.iter().any(strong);
    let vowel_count = joined.iter().filter(|p| p.is_vowel()).count();
    let mut seen = 0;
    for phone in &mut joined {
        if !phone.is_vowel() {
            continue;
        }
        seen += 1;
        let weak = matches!(phone, Phone::I | Phone::U);
        if weak && (any_strong || seen < vowel_count) {
            *phone = if *phone == Phone::I {
                Phone::J
            } else {
                Phone::W
            };
        }
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::singer::phones::Dialect;
    use crate::singer::syllable::{syllable_ranges, units};

    fn ipa(word: &str) -> String {
        let chars: Vec<char> = word.chars().collect();
        let u = units(&chars);
        let ranges = syllable_ranges(&u);
        let mut context = Context::default();
        let mut syllables = word_phones(word, &u, &ranges, &mut context);
        assimilate_nasals(syllables.iter_mut());
        syllables
            .iter()
            .map(|s| {
                s.iter()
                    .map(|p| p.ipa(Dialect::Neutro))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join(" · ")
    }

    #[test]
    fn contract_examples() {
        let cases = [
            ("la", "l a"),
            ("queso", "k e · s o"),
            ("guerra", "g e · r a"),
            ("pingüino", "p i ŋ · g w i · n o"),
            ("cielo", "s j e · l o"),
            ("lluvia", "ʝ u · β j a"),
            ("yo", "ʝ o"),
            ("rey", "r e j"),
            ("ahora", "a · o · ɾ a"),
            ("mucho", "m u · tʃ o"),
            ("taxi", "t a · k s i"),
            ("méxico", "m e · x i · k o"),
            ("cantar", "k a n · t a ɾ"),
            ("honra", "o n · r a"),
        ];
        for (word, expected) in cases {
            assert_eq!(ipa(word), expected, "{word}");
        }
    }

    #[test]
    fn sinalefa_turns_a_weak_vowel_into_a_glide() {
        assert_eq!(
            join_nucleus(&[Phone::M, Phone::I], &[Phone::A, Phone::L]),
            vec![Phone::M, Phone::J, Phone::A, Phone::L]
        );
        assert_eq!(
            join_nucleus(&[Phone::K, Phone::E], &[Phone::E, Phone::S]),
            vec![Phone::K, Phone::E, Phone::E, Phone::S]
        );
    }
}
