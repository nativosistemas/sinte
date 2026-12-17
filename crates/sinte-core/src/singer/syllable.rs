//! Sílabas: el tipo `Syllable` que llega al audio y el silabeo del español por reglas
//! (contracts/lyric-syntax.md, «Silabeo»).

use super::phones::{Dialect, Phone};
use crate::constants::{MAX_PHONES_PER_SYLLABLE, SYLLABLE_TEXT_BYTES};

/// Sílaba lista para cantar: `Copy` y de tamaño fijo (data-model, «Syllable»).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Syllable {
    phones: [Phone; MAX_PHONES_PER_SYLLABLE],
    len: u8,
    nucleus: (u8, u8),
    text: [u8; SYLLABLE_TEXT_BYTES],
    text_len: u8,
}

/// Sílaba o melisma: lo que canta una nota.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SungSyllable {
    /// Una sílaba.
    Syllable(Syllable),
    /// La nota alarga la vocal anterior con otra altura.
    Melisma,
}

/// La sílaba no cabe en [`MAX_PHONES_PER_SYLLABLE`] o no tiene vocal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyllableBuildError {
    /// Más de 8 fonemas.
    TooLong,
    /// Ningún fonema vocálico.
    NoVowel,
}

impl Syllable {
    /// Construye la sílaba. El núcleo va del primer al último fonema vocálico. El texto se
    /// recorta a 16 bytes en un límite de carácter.
    ///
    /// # Errors
    /// [`SyllableBuildError`].
    pub fn new(phones: &[Phone], text: &str) -> Result<Self, SyllableBuildError> {
        if phones.len() > MAX_PHONES_PER_SYLLABLE {
            return Err(SyllableBuildError::TooLong);
        }
        let vocalic = |p: &Phone| p.class().is_vocalic();
        let first = phones
            .iter()
            .position(vocalic)
            .ok_or(SyllableBuildError::NoVowel)?;
        let last = phones.iter().rposition(vocalic).unwrap_or(first);
        let mut stored = [Phone::A; MAX_PHONES_PER_SYLLABLE];
        for (slot, phone) in stored.iter_mut().zip(phones) {
            *slot = *phone;
        }
        let mut cut = text.len().min(SYLLABLE_TEXT_BYTES);
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        let mut bytes = [0; SYLLABLE_TEXT_BYTES];
        for (slot, b) in bytes.iter_mut().zip(text.bytes().take(cut)) {
            *slot = b;
        }
        Ok(Self {
            phones: stored,
            len: small(phones.len()),
            nucleus: (small(first), small(last + 1)),
            text: bytes,
            text_len: small(cut),
        })
    }

    /// Fonemas de la sílaba.
    pub fn phones(&self) -> &[Phone] {
        self.phones.get(..usize::from(self.len)).unwrap_or(&[])
    }

    /// Consonantes de ataque (antes del núcleo).
    pub fn onset(&self) -> &[Phone] {
        self.phones()
            .get(..usize::from(self.nucleus.0))
            .unwrap_or(&[])
    }

    /// Núcleo: vocal y semivocales.
    pub fn nucleus(&self) -> &[Phone] {
        self.phones()
            .get(usize::from(self.nucleus.0)..usize::from(self.nucleus.1))
            .unwrap_or(&[])
    }

    /// Consonantes de coda (después del núcleo).
    pub fn coda(&self) -> &[Phone] {
        self.phones()
            .get(usize::from(self.nucleus.1)..)
            .unwrap_or(&[])
    }

    /// Vocal principal del núcleo (la última vocal; una semivocal si no hay vocal).
    pub fn main_vowel(&self) -> Phone {
        let nucleus = self.nucleus();
        nucleus
            .iter()
            .rev()
            .find(|p| p.is_vowel())
            .or_else(|| nucleus.last())
            .copied()
            .unwrap_or(Phone::A)
    }

    /// Texto de la sílaba (para el panel).
    pub fn text(&self) -> &str {
        let bytes = self.text.get(..usize::from(self.text_len)).unwrap_or(&[]);
        std::str::from_utf8(bytes).unwrap_or("")
    }

    /// Fonemas en IPA separados por espacios (`"k a n"`).
    pub fn ipa(&self, dialect: Dialect) -> String {
        self.phones()
            .iter()
            .map(|p| p.ipa(dialect))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// `usize ≤ 255` a `u8` (los largos de una sílaba siempre caben).
fn small(n: usize) -> u8 {
    u8::try_from(n).unwrap_or(u8::MAX)
}

/// Unidad ortográfica: una letra o un dígrafo (contracts/lyric-syntax.md, «Silabeo», regla 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    /// Vocal. `base` sin tilde (`a e i o u`); `y` final se trata como `i`.
    Vowel {
        /// Vocal sin tilde ni diéresis.
        base: char,
        /// Lleva tilde.
        accent: bool,
        /// Es una `ü`.
        diaeresis: bool,
    },
    /// Consonante o dígrafo consonántico.
    Cons(Cons),
    /// `h` muda.
    Silent,
}

/// Consonantes y dígrafos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cons {
    B,
    C,
    Ch,
    D,
    F,
    G,
    /// `gu` ante e/i (u muda).
    Gu,
    J,
    K,
    L,
    Ll,
    M,
    N,
    Ny,
    P,
    /// `q` o `qu` ante e/i.
    Q,
    R,
    Rr,
    S,
    T,
    V,
    W,
    X,
    /// `y` consonántica.
    Y,
    Z,
}

impl Unit {
    /// Vocal fuerte (a, e, o, o una í/ú con tilde): dos fuertes seguidas forman hiato.
    pub(crate) const fn is_strong(self) -> bool {
        match self {
            Self::Vowel { base, accent, .. } => accent || matches!(base, 'a' | 'e' | 'o'),
            _ => false,
        }
    }

    pub(crate) const fn is_vowel(self) -> bool {
        matches!(self, Self::Vowel { .. })
    }

    /// `true` si es una vocal anterior (e, i): decide c/g suaves.
    pub(crate) const fn is_front_vowel(self) -> bool {
        matches!(
            self,
            Self::Vowel {
                base: 'e' | 'i',
                ..
            }
        )
    }
}

/// Unidad con el tramo de texto que la escribe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnitText {
    pub(crate) unit: Unit,
    pub(crate) text: String,
}

const fn vowel_of(c: char) -> Option<Unit> {
    let (base, accent, diaeresis) = match c {
        'a' => ('a', false, false),
        'e' => ('e', false, false),
        'i' => ('i', false, false),
        'o' => ('o', false, false),
        'u' => ('u', false, false),
        'á' => ('a', true, false),
        'é' => ('e', true, false),
        'í' => ('i', true, false),
        'ó' => ('o', true, false),
        'ú' => ('u', true, false),
        'ü' => ('u', false, true),
        _ => return None,
    };
    Some(Unit::Vowel {
        base,
        accent,
        diaeresis,
    })
}

const fn cons_of(c: char) -> Cons {
    match c {
        'b' => Cons::B,
        'c' => Cons::C,
        'd' => Cons::D,
        'f' => Cons::F,
        'g' => Cons::G,
        'j' => Cons::J,
        'k' => Cons::K,
        'l' => Cons::L,
        'm' => Cons::M,
        'n' => Cons::N,
        'ñ' => Cons::Ny,
        'p' => Cons::P,
        'q' => Cons::Q,
        'r' => Cons::R,
        's' => Cons::S,
        't' => Cons::T,
        'v' => Cons::V,
        'w' => Cons::W,
        'x' => Cons::X,
        'y' => Cons::Y,
        _ => Cons::Z,
    }
}

fn is_front(c: Option<&char>) -> bool {
    matches!(c, Some('e' | 'i' | 'é' | 'í'))
}

/// Convierte una palabra (sin `/`) en unidades: dígrafos, `h` muda, `y` vocal o consonante.
pub(crate) fn units(word: &[char]) -> Vec<UnitText> {
    let mut out = Vec::with_capacity(word.len());
    let mut i = 0;
    while let Some(&c) = word.get(i) {
        let next = word.get(i + 1);
        let after = word.get(i + 2);
        let (unit, len) = match (c, next) {
            ('c', Some('h')) => (Unit::Cons(Cons::Ch), 2),
            ('l', Some('l')) => (Unit::Cons(Cons::Ll), 2),
            ('r', Some('r')) => (Unit::Cons(Cons::Rr), 2),
            ('q', Some('u')) if is_front(after) => (Unit::Cons(Cons::Q), 2),
            ('g', Some('u')) if is_front(after) => (Unit::Cons(Cons::Gu), 2),
            ('h', _) => (Unit::Silent, 1),
            ('y', _) => (y_unit(word, i), 1),
            _ => (vowel_of(c).unwrap_or(Unit::Cons(cons_of(c))), 1),
        };
        let text = word.iter().skip(i).take(len).collect();
        out.push(UnitText { unit, text });
        i += len;
    }
    out
}

/// `y` es vocal sola, al final de la palabra o ante consonante; si no, consonante.
fn y_unit(word: &[char], i: usize) -> Unit {
    let vowel = Unit::Vowel {
        base: 'i',
        accent: false,
        diaeresis: false,
    };
    match word.get(i + 1) {
        None => vowel,
        Some(&next) if vowel_of(next).is_none() && next != 'h' => vowel,
        Some(_) => Unit::Cons(Cons::Y),
    }
}

/// Grupos consonánticos que no se separan (regla 4).
pub(crate) const fn inseparable(a: Unit, b: Unit) -> bool {
    matches!(
        (a, b),
        (
            Unit::Cons(Cons::P | Cons::B | Cons::C | Cons::K | Cons::G | Cons::F),
            Unit::Cons(Cons::R | Cons::L)
        ) | (Unit::Cons(Cons::T | Cons::D), Unit::Cons(Cons::R))
    )
}

/// Tramos de núcleo: índices `[desde, hasta]` de unidades vocálicas (con `h` muda entre vocales),
/// partidos donde hay hiato (regla 1).
fn nuclei(units: &[UnitText]) -> Vec<(usize, usize)> {
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut last_vowel: Option<usize> = None;
    for (i, u) in units.iter().enumerate() {
        if !u.unit.is_vowel() {
            if !matches!(u.unit, Unit::Silent) {
                last_vowel = None;
            }
            continue;
        }
        let joins = last_vowel
            .and_then(|prev| units.get(prev))
            .is_some_and(|prev| !(prev.unit.is_strong() && u.unit.is_strong()));
        match spans.last_mut() {
            Some(span) if joins => span.1 = i,
            _ => spans.push((i, i)),
        }
        last_vowel = Some(i);
    }
    spans
}

/// Primera unidad de la sílaba siguiente en el hueco de consonantes `(desde, hasta)` entre dos
/// núcleos (reglas 3–5).
fn split_point(units: &[UnitText], from: usize, to: usize) -> usize {
    let count = to.saturating_sub(from);
    let unit = |i: usize| units.get(i).map_or(Unit::Silent, |u| u.unit);
    match count {
        0 => to,
        1 => from,
        _ if inseparable(unit(to - 2), unit(to - 1)) => to - 2,
        _ => to - 1,
    }
}

/// Parte las unidades de una palabra en sílabas: rangos `[desde, hasta)`.
pub(crate) fn syllable_ranges(units: &[UnitText]) -> Vec<(usize, usize)> {
    let spans = nuclei(units);
    if spans.is_empty() {
        return Vec::new();
    }
    let mut starts = vec![0];
    for pair in spans.windows(2) {
        if let [a, b] = pair {
            starts.push(split_point(units, a.1 + 1, b.0));
        }
    }
    let mut ranges = Vec::with_capacity(starts.len());
    for (k, start) in starts.iter().enumerate() {
        let end = starts.get(k + 1).copied().unwrap_or(units.len());
        ranges.push((*start, end));
    }
    ranges
}

/// Silabeo ortográfico de una palabra (sin signos): `"canción"` → `["can", "ción"]`. Los
/// cortes manuales (`/`) reemplazan al silabeo automático. Para la tabla de pruebas (SC-2203).
pub fn syllabify(word: &str) -> Vec<String> {
    let lower: String = word.to_lowercase();
    let mut out = Vec::new();
    for part in lower.split('/').filter(|p| !p.is_empty()) {
        let chars: Vec<char> = part.chars().collect();
        let units = units(&chars);
        let ranges = if lower.contains('/') {
            vec![(0, units.len())]
        } else {
            syllable_ranges(&units)
        };
        for (from, to) in ranges {
            let text: String = units
                .get(from..to)
                .unwrap_or(&[])
                .iter()
                .map(|u| u.text.as_str())
                .collect();
            out.push(text);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syllable_is_copy_and_split_in_parts() {
        let s = Syllable::new(&[Phone::K, Phone::A, Phone::N], "can").unwrap();
        let copy = s;
        assert_eq!(copy.onset(), &[Phone::K]);
        assert_eq!(copy.nucleus(), &[Phone::A]);
        assert_eq!(copy.coda(), &[Phone::N]);
        assert_eq!(copy.text(), "can");
        assert_eq!(copy.ipa(Dialect::Neutro), "k a n");
        assert_eq!(copy.main_vowel(), Phone::A);
    }

    #[test]
    fn nucleus_includes_glides() {
        let s = Syllable::new(&[Phone::S, Phone::J, Phone::O, Phone::N], "ción").unwrap();
        assert_eq!(s.nucleus(), &[Phone::J, Phone::O]);
        assert_eq!(s.main_vowel(), Phone::O);
    }

    #[test]
    fn limits_are_checked() {
        let nine = [Phone::A; 9];
        assert_eq!(Syllable::new(&nine, "x"), Err(SyllableBuildError::TooLong));
        assert_eq!(
            Syllable::new(&[Phone::S, Phone::T], "st"),
            Err(SyllableBuildError::NoVowel)
        );
        assert!(Syllable::new(&[Phone::A; 8], "a").is_ok());
    }

    #[test]
    fn text_is_cut_on_a_char_boundary() {
        let s = Syllable::new(&[Phone::A], "ááááááááá").unwrap();
        assert_eq!(s.text(), "áááááááá");
        let s = Syllable::new(&[Phone::A], "aáááááááá").unwrap();
        assert_eq!(s.text(), "aááááááá");
        assert!(s.text().len() <= SYLLABLE_TEXT_BYTES);
    }

    #[test]
    fn contract_examples() {
        let cases = [
            ("canción", vec!["can", "ción"]),
            ("país", vec!["pa", "ís"]),
            ("paisaje", vec!["pai", "sa", "je"]),
            ("cielo", vec!["cie", "lo"]),
            ("guerra", vec!["gue", "rra"]),
            ("pingüino", vec!["pin", "güi", "no"]),
            ("instrumento", vec!["ins", "tru", "men", "to"]),
            ("construir", vec!["cons", "truir"]),
            ("leer", vec!["le", "er"]),
            ("ahí", vec!["a", "hí"]),
            ("buey", vec!["buey"]),
            ("atlas", vec!["at", "las"]),
            ("ma/ri/po/sa", vec!["ma", "ri", "po", "sa"]),
        ];
        for (word, expected) in cases {
            assert_eq!(syllabify(word), expected, "{word}");
        }
    }
}
