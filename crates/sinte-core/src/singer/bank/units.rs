//! Contextos del español que eligen un fragmento del banco (research R3): grupos de ataque y de
//! coda, vocal previa y vocal. Tablas `const`: elegir un contexto en el audio es buscar en un
//! array chico, sin reservas.

use crate::constants::{MAX_CODA_CLUSTERS, MAX_ONSET_CLUSTERS};
use crate::singer::phones::Phone;

/// Vocal de una unidad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Vowel {
    /// /a/
    A,
    /// /e/
    E,
    /// /i/
    I,
    /// /o/
    O,
    /// /u/
    U,
}

impl Vowel {
    /// Las cinco, en orden de índice.
    pub const ALL: [Self; 5] = [Self::A, Self::E, Self::I, Self::O, Self::U];

    /// Vocal de un fonema vocálico (las semivocales cuentan como su vocal).
    pub const fn of(phone: Phone) -> Option<Self> {
        match phone {
            Phone::A => Some(Self::A),
            Phone::E => Some(Self::E),
            Phone::I | Phone::J => Some(Self::I),
            Phone::O => Some(Self::O),
            Phone::U | Phone::W => Some(Self::U),
            _ => None,
        }
    }

    /// Índice estable (0..5).
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Letra de la vocal.
    pub const fn letter(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::E => "e",
            Self::I => "i",
            Self::O => "o",
            Self::U => "u",
        }
    }
}

/// Lo que suena antes de un ataque.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Prev {
    /// Silencio (comienzo de frase).
    Silence,
    /// Una vocal (legato).
    Vowel(Vowel),
    /// Una «n» de coda (bancos VCV tienen «n ta»).
    N,
}

impl Prev {
    /// Cantidad de valores.
    pub const COUNT: usize = 7;

    /// Índice estable (0..7).
    pub const fn index(self) -> usize {
        match self {
            Self::Silence => 0,
            Self::Vowel(v) => 1 + v.index(),
            Self::N => 6,
        }
    }

    /// Todos, en orden de índice.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Silence,
        Self::Vowel(Vowel::A),
        Self::Vowel(Vowel::E),
        Self::Vowel(Vowel::I),
        Self::Vowel(Vowel::O),
        Self::Vowel(Vowel::U),
        Self::N,
    ];
}

use Phone as P;

/// Grupos de ataque del español (fonemas ya realizados por dialecto). El índice 0 es «sin
/// consonante».
pub const ONSET_CLUSTERS: &[&[Phone]] = &[
    &[],
    &[P::P],
    &[P::T],
    &[P::K],
    &[P::B],
    &[P::D],
    &[P::G],
    &[P::BetaA],
    &[P::DeltaA],
    &[P::GammaA],
    &[P::F],
    &[P::S],
    &[P::X],
    &[P::Sh],
    &[P::Zh],
    &[P::Yod],
    &[P::Ch],
    &[P::M],
    &[P::N],
    &[P::Ny],
    &[P::L],
    &[P::Tap],
    &[P::Trill],
    &[P::P, P::Tap],
    &[P::B, P::Tap],
    &[P::T, P::Tap],
    &[P::D, P::Tap],
    &[P::K, P::Tap],
    &[P::G, P::Tap],
    &[P::F, P::Tap],
    &[P::BetaA, P::Tap],
    &[P::DeltaA, P::Tap],
    &[P::GammaA, P::Tap],
    &[P::P, P::L],
    &[P::B, P::L],
    &[P::K, P::L],
    &[P::G, P::L],
    &[P::F, P::L],
    &[P::T, P::L],
    &[P::BetaA, P::L],
    &[P::GammaA, P::L],
];

/// Grupos de coda del español. El índice 0 es «sin coda».
pub const CODA_CLUSTERS: &[&[Phone]] = &[
    &[],
    &[P::S],
    &[P::N],
    &[P::L],
    &[P::Tap],
    &[P::DeltaA],
    &[P::M],
    &[P::Ng],
    &[P::K],
    &[P::P],
    &[P::BetaA],
    &[P::T],
    &[P::GammaA],
    &[P::X],
    &[P::N, P::S],
    &[P::K, P::S],
];

const _: () = assert!(ONSET_CLUSTERS.len() <= MAX_ONSET_CLUSTERS);
const _: () = assert!(CODA_CLUSTERS.len() <= MAX_CODA_CLUSTERS);

fn same(a: &[Phone], b: &[Phone]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x == y)
}

/// Índice del grupo de ataque de `phones`. Un grupo que no está en la tabla se reduce a su
/// última consonante; si tampoco está, a «sin consonante».
pub fn onset_index(phones: &[Phone]) -> u8 {
    let find = |p: &[Phone]| ONSET_CLUSTERS.iter().position(|c| same(c, p));
    let found = find(phones)
        .or_else(|| phones.last().and_then(|last| find(&[*last])))
        .unwrap_or(0);
    u8::try_from(found).unwrap_or(0)
}

/// Índice del grupo de coda de `phones`. Un grupo que no está se reduce a su primera consonante.
pub fn coda_index(phones: &[Phone]) -> u8 {
    let find = |p: &[Phone]| CODA_CLUSTERS.iter().position(|c| same(c, p));
    let found = find(phones)
        .or_else(|| phones.first().and_then(|first| find(&[*first])))
        .unwrap_or(0);
    u8::try_from(found).unwrap_or(0)
}

/// Contexto que elige un fragmento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnitKey {
    /// Ataque: lo previo, el grupo (índice en [`ONSET_CLUSTERS`]) y la vocal.
    Onset {
        /// Lo que suena antes.
        prev: Prev,
        /// Grupo de ataque.
        cluster: u8,
        /// Vocal.
        vowel: Vowel,
    },
    /// Coda: la vocal y el grupo (índice en [`CODA_CLUSTERS`]).
    Coda {
        /// Vocal.
        vowel: Vowel,
        /// Grupo de coda.
        cluster: u8,
    },
    /// Final de frase tras la vocal.
    Ending {
        /// Vocal.
        vowel: Vowel,
    },
}

/// Unidad que el articulador anuncia: el fragmento que corresponde a `key` tiene que llegar a su
/// punto de anclaje (fin del `preutterance`) en el frame absoluto `anchor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitCue {
    /// Contexto.
    pub key: UnitKey,
    /// Frame absoluto del ancla: comienzo de la vocal (ataque) o de la consonante (coda, final).
    pub anchor: u64,
    /// Número creciente de la unidad.
    pub id: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clusters_are_found_and_reduced() {
        assert_eq!(onset_index(&[]), 0);
        assert_eq!(
            ONSET_CLUSTERS[usize::from(onset_index(&[P::T, P::Tap]))],
            &[P::T, P::Tap]
        );
        assert_eq!(
            ONSET_CLUSTERS[usize::from(onset_index(&[P::S, P::Tap]))],
            &[P::Tap]
        );
        assert_eq!(
            CODA_CLUSTERS[usize::from(coda_index(&[P::N, P::S]))],
            &[P::N, P::S]
        );
        assert_eq!(
            CODA_CLUSTERS[usize::from(coda_index(&[P::B, P::S]))],
            &[] as &[Phone]
        );
    }

    #[test]
    fn indices_are_dense() {
        for (i, p) in Prev::ALL.iter().enumerate() {
            assert_eq!(p.index(), i);
        }
        for (i, v) in Vowel::ALL.iter().enumerate() {
            assert_eq!(v.index(), i);
        }
    }
}
