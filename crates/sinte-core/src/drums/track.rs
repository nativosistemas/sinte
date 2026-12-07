//! Pistas, pasos e índices de la caja de ritmos (spec 009, data-model «Identificadores»).

use crate::constants::{DRUM_PATTERN_NOTE_FIRST, DRUM_PATTERNS, DRUM_STEPS};
use crate::events::Note;

/// Una de las 8 pistas, en orden fijo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Track {
    /// Bombo.
    Kick,
    /// Caja.
    Snare,
    /// Palmada.
    Clap,
    /// Charles cerrado (corta al abierto).
    ClosedHat,
    /// Charles abierto.
    OpenHat,
    /// Tom grave.
    LowTom,
    /// Tom agudo.
    HighTom,
    /// Aro (rim shot).
    Rim,
}

impl Track {
    /// Todas las pistas, en orden de índice.
    pub const ALL: [Self; 8] = [
        Self::Kick,
        Self::Snare,
        Self::Clap,
        Self::ClosedHat,
        Self::OpenHat,
        Self::LowTom,
        Self::HighTom,
        Self::Rim,
    ];

    /// Índice estable `0..8`.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Pista a partir de su índice.
    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    /// Nota del mapa General MIDI de percusión (FR-920).
    pub const fn gm_note(self) -> u8 {
        match self {
            Self::Kick => 36,
            Self::Snare => 38,
            Self::Clap => 39,
            Self::ClosedHat => 42,
            Self::OpenHat => 46,
            Self::LowTom => 45,
            Self::HighTom => 50,
            Self::Rim => 37,
        }
    }

    /// Pista que dispara `note` según el mapa General MIDI, si hay.
    pub fn from_gm_note(note: Note) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.gm_note() == note.value())
    }

    /// Nombre corto para la GUI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Kick => "KICK",
            Self::Snare => "SNARE",
            Self::Clap => "CLAP",
            Self::ClosedHat => "CL HAT",
            Self::OpenHat => "OP HAT",
            Self::LowTom => "LO TOM",
            Self::HighTom => "HI TOM",
            Self::Rim => "RIM",
        }
    }

    /// Prefijo estable de las claves de sus parámetros (`kick_level`…).
    pub const fn key(self) -> &'static str {
        match self {
            Self::Kick => "kick",
            Self::Snare => "snare",
            Self::Clap => "clap",
            Self::ClosedHat => "chat",
            Self::OpenHat => "ohat",
            Self::LowTom => "ltom",
            Self::HighTom => "htom",
            Self::Rim => "rim",
        }
    }
}

/// Estado de un paso de la rejilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Step {
    /// No suena.
    #[default]
    Off,
    /// Suena con la velocidad normal.
    Normal,
    /// Suena con acento.
    Accent,
}

impl Step {
    /// Siguiente estado al hacer clic: apagado → normal → acento → apagado.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::Normal,
            Self::Normal => Self::Accent,
            Self::Accent => Self::Off,
        }
    }

    /// Código de 2 bits (00 apagado, 01 normal, 10 acento).
    pub const fn bits(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::Normal => 1,
            Self::Accent => 2,
        }
    }

    /// Estado a partir de su código de 2 bits; el código 3 (no usado) se lee como apagado.
    pub const fn from_bits(bits: u32) -> Self {
        match bits & 0b11 {
            1 => Self::Normal,
            2 => Self::Accent,
            _ => Self::Off,
        }
    }
}

/// Índice de paso `0..16`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StepIndex(u8);

impl StepIndex {
    /// Índice válido o `None` si `index >= 16`.
    pub fn new(index: usize) -> Option<Self> {
        u8::try_from(index)
            .ok()
            .filter(|i| usize::from(*i) < DRUM_STEPS)
            .map(Self)
    }

    /// Valor `0..16`.
    pub const fn get(self) -> usize {
        self.0 as usize
    }

    /// Los 16 pasos, en orden.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..DRUM_STEPS).filter_map(Self::new)
    }
}

/// Índice de patrón `0..16` (se muestra 1–16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct PatternIndex(u8);

impl PatternIndex {
    /// Índice válido o `None` si `index >= 16`.
    pub fn new(index: usize) -> Option<Self> {
        u8::try_from(index)
            .ok()
            .filter(|i| usize::from(*i) < DRUM_PATTERNS)
            .map(Self)
    }

    /// Patrón a partir de su número visible 1–16 (saturado, como el parámetro `pattern`).
    pub fn from_number(number: f32) -> Self {
        let clamped = if number.is_finite() {
            number.round().clamp(1.0, 16.0)
        } else {
            1.0
        };
        // `clamped ∈ [1, 16]` ⇒ cabe en `u8`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = clamped as u8 - 1;
        Self(index)
    }

    /// Valor `0..16`.
    pub const fn get(self) -> usize {
        self.0 as usize
    }

    /// Número visible 1–16.
    pub const fn number(self) -> u8 {
        self.0 + 1
    }

    /// Los 16 patrones, en orden.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..DRUM_PATTERNS).filter_map(Self::new)
    }
}

/// Velocidad MIDI ya validada `1..=127` (la 0 se ha convertido en Note Off en la frontera).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Velocity(u8);

impl Velocity {
    /// Velocidad válida o `None` si está fuera de `1..=127`.
    pub const fn new(value: u8) -> Option<Self> {
        if value >= 1 && value <= 127 {
            Some(Self(value))
        } else {
            None
        }
    }

    /// Valor `1..=127`.
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// Patrón que elige `note` (12..=27 → 1..=16, FR-924), si está en esa zona.
pub fn pattern_for_note(note: Note) -> Option<PatternIndex> {
    note.value()
        .checked_sub(DRUM_PATTERN_NOTE_FIRST)
        .and_then(|i| PatternIndex::new(usize::from(i)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(value: u8) -> Note {
        Note::new(value).unwrap()
    }

    #[test]
    fn gm_map_matches_fr_920_and_is_reversible() {
        let expected = [36, 38, 39, 42, 46, 45, 50, 37];
        for (track, gm) in Track::ALL.into_iter().zip(expected) {
            assert_eq!(track.gm_note(), gm);
            assert_eq!(Track::from_gm_note(note(gm)), Some(track));
        }
        for value in (0..=127).filter(|v| !expected.contains(v)) {
            assert_eq!(Track::from_gm_note(note(value)), None, "nota {value}");
        }
    }

    #[test]
    fn pattern_notes_are_12_to_27() {
        for value in 0..=127u8 {
            let expected = (12..=27).contains(&value).then(|| usize::from(value - 12));
            assert_eq!(
                pattern_for_note(note(value)).map(PatternIndex::get),
                expected
            );
        }
    }

    #[test]
    fn indices_are_stable_and_bounded() {
        for (i, t) in Track::ALL.into_iter().enumerate() {
            assert_eq!(t.index(), i);
            assert_eq!(Track::from_index(i), Some(t));
        }
        assert_eq!(Track::from_index(8), None);
        assert_eq!(StepIndex::new(15).map(StepIndex::get), Some(15));
        assert_eq!(StepIndex::new(16), None);
        assert_eq!(PatternIndex::new(16), None);
        assert_eq!(StepIndex::all().count(), 16);
        assert_eq!(PatternIndex::all().count(), 16);
    }

    #[test]
    fn pattern_numbers_saturate() {
        assert_eq!(PatternIndex::from_number(1.0).get(), 0);
        assert_eq!(PatternIndex::from_number(16.0).number(), 16);
        assert_eq!(PatternIndex::from_number(99.0).number(), 16);
        assert_eq!(PatternIndex::from_number(-3.0).number(), 1);
        assert_eq!(PatternIndex::from_number(f32::NAN).number(), 1);
    }

    #[test]
    fn step_cycles_and_codes() {
        assert_eq!(Step::Off.next(), Step::Normal);
        assert_eq!(Step::Normal.next(), Step::Accent);
        assert_eq!(Step::Accent.next(), Step::Off);
        for s in [Step::Off, Step::Normal, Step::Accent] {
            assert_eq!(Step::from_bits(s.bits()), s);
        }
        assert_eq!(Step::from_bits(3), Step::Off);
    }

    #[test]
    fn velocity_bounds() {
        assert!(Velocity::new(0).is_none());
        assert!(Velocity::new(128).is_none());
        assert_eq!(Velocity::new(127).map(Velocity::get), Some(127));
    }
}
