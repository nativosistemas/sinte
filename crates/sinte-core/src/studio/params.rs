//! Parámetros de mezcla y transporte del estudio (data-model «Parámetros de estudio»): VOLUME,
//! PAN, MUTE y SOLO de las 8 pistas, MASTER, TEMPO y METRO, en un `ParamStoreOf` como los de
//! los instrumentos.

use super::arrangement::TrackIndex;
use crate::constants::{MAX_TEMPO_BPM, MIN_TEMPO_BPM, STUDIO_MAX_GAIN, STUDIO_MAX_TRACKS};
use crate::params::{ParamKind, ParamSpecOf, ParamTable, Taper, Unit};

/// Parámetros por pista.
const PER_TRACK: usize = 4;
const VOLUME: usize = 0;
const PAN: usize = 1;
const MUTE: usize = 2;
const SOLO: usize = 3;
const MASTER_INDEX: usize = STUDIO_MAX_TRACKS * PER_TRACK;
const TEMPO_INDEX: usize = MASTER_INDEX + 1;
const METRONOME_INDEX: usize = MASTER_INDEX + 2;

/// Especificación de un parámetro del estudio.
pub type StudioSpec = ParamSpecOf<StudioParamId>;

/// Identificador estable de un parámetro del estudio (índice `< COUNT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StudioParamId(u8);

impl StudioParamId {
    /// Número de parámetros.
    pub const COUNT: usize = METRONOME_INDEX + 1;
    /// VOLUME del MASTER.
    pub const MASTER_VOLUME: Self = Self::at(MASTER_INDEX);
    /// TEMPO (BPM).
    pub const TEMPO: Self = Self::at(TEMPO_INDEX);
    /// METRO (clic en la salida en vivo).
    pub const METRONOME: Self = Self::at(METRONOME_INDEX);
    /// Todos, en orden de índice.
    pub const ALL: [Self; Self::COUNT] = all_ids();

    const fn at(index: usize) -> Self {
        // `index < COUNT ≤ 255` en todas las llamadas.
        #[allow(clippy::cast_possible_truncation)]
        Self(index as u8)
    }

    const fn track_param(track: TrackIndex, which: usize) -> Self {
        Self::at(track.get() * PER_TRACK + which)
    }

    /// VOLUME de una pista.
    pub const fn volume(track: TrackIndex) -> Self {
        Self::track_param(track, VOLUME)
    }

    /// PAN de una pista.
    pub const fn pan(track: TrackIndex) -> Self {
        Self::track_param(track, PAN)
    }

    /// MUTE de una pista.
    pub const fn mute(track: TrackIndex) -> Self {
        Self::track_param(track, MUTE)
    }

    /// SOLO de una pista.
    pub const fn solo(track: TrackIndex) -> Self {
        Self::track_param(track, SOLO)
    }

    /// Índice estable.
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// Clave estable para archivos y logs.
    pub fn key(self) -> &'static str {
        KEYS.get(self.index()).copied().unwrap_or("")
    }

    /// Especificación.
    pub fn spec(self) -> &'static StudioSpec {
        SPECS.get(self.index()).unwrap_or(&FALLBACK_SPEC)
    }
}

// `i < COUNT` en el bucle: el índice nunca se sale (en `const` no hay `get_mut`).
#[allow(clippy::indexing_slicing)]
const fn all_ids() -> [StudioParamId; StudioParamId::COUNT] {
    let mut ids = [StudioParamId(0); StudioParamId::COUNT];
    let mut i = 0;
    while i < StudioParamId::COUNT {
        ids[i] = StudioParamId::at(i);
        i += 1;
    }
    ids
}

impl ParamTable for StudioParamId {
    const COUNT: usize = Self::COUNT;

    fn all() -> &'static [Self] {
        &Self::ALL
    }

    fn index(self) -> usize {
        Self::index(self)
    }

    fn key(self) -> &'static str {
        Self::key(self)
    }

    fn spec(self) -> &'static StudioSpec {
        Self::spec(self)
    }

    fn choice_label(self, _index: u8) -> Option<&'static str> {
        None
    }
}

static KEYS: [&str; StudioParamId::COUNT] = [
    "track1_volume",
    "track1_pan",
    "track1_mute",
    "track1_solo",
    "track2_volume",
    "track2_pan",
    "track2_mute",
    "track2_solo",
    "track3_volume",
    "track3_pan",
    "track3_mute",
    "track3_solo",
    "track4_volume",
    "track4_pan",
    "track4_mute",
    "track4_solo",
    "track5_volume",
    "track5_pan",
    "track5_mute",
    "track5_solo",
    "track6_volume",
    "track6_pan",
    "track6_mute",
    "track6_solo",
    "track7_volume",
    "track7_pan",
    "track7_mute",
    "track7_solo",
    "track8_volume",
    "track8_pan",
    "track8_mute",
    "track8_solo",
    "master_volume",
    "tempo",
    "metronome",
];

const fn spec(
    index: usize,
    name: &'static str,
    range: (f32, f32, f32),
    kind: ParamKind,
    unit: Unit,
) -> StudioSpec {
    StudioSpec {
        id: StudioParamId::at(index),
        name,
        min: range.0,
        max: range.1,
        default: range.2,
        kind,
        unit,
        taper: Taper::Linear,
    }
}

const fn spec_for(index: usize) -> StudioSpec {
    if index == MASTER_INDEX {
        return spec(
            index,
            "MASTER",
            (0.0, STUDIO_MAX_GAIN, 0.8),
            ParamKind::Continuous,
            Unit::Decibels,
        );
    }
    if index == TEMPO_INDEX {
        return spec(
            index,
            "TEMPO",
            (MIN_TEMPO_BPM, MAX_TEMPO_BPM, 120.0),
            ParamKind::Continuous,
            Unit::Bpm,
        );
    }
    if index == METRONOME_INDEX {
        return spec(
            index,
            "METRO",
            (0.0, 1.0, 0.0),
            ParamKind::Toggle,
            Unit::None,
        );
    }
    match index % PER_TRACK {
        VOLUME => spec(
            index,
            "VOLUME",
            (0.0, STUDIO_MAX_GAIN, 1.0),
            ParamKind::Continuous,
            Unit::Decibels,
        ),
        PAN => spec(
            index,
            "PAN",
            (-1.0, 1.0, 0.0),
            ParamKind::Continuous,
            Unit::Pan,
        ),
        MUTE => spec(index, "M", (0.0, 1.0, 0.0), ParamKind::Toggle, Unit::None),
        _ => spec(index, "S", (0.0, 1.0, 0.0), ParamKind::Toggle, Unit::None),
    }
}

#[allow(clippy::indexing_slicing)]
const fn all_specs() -> [StudioSpec; StudioParamId::COUNT] {
    let mut specs = [FALLBACK_SPEC; StudioParamId::COUNT];
    let mut i = 0;
    while i < StudioParamId::COUNT {
        specs[i] = spec_for(i);
        i += 1;
    }
    specs
}

/// Nunca se usa: `index() < COUNT` por construcción (evita un camino de panic).
const FALLBACK_SPEC: StudioSpec = spec(
    0,
    "VOLUME",
    (0.0, STUDIO_MAX_GAIN, 1.0),
    ParamKind::Continuous,
    Unit::Decibels,
);

static SPECS: [StudioSpec; StudioParamId::COUNT] = all_specs();

/// Instantánea de los parámetros del estudio (la consume el motor).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StudioParams {
    values: [f32; StudioParamId::COUNT],
}

impl Default for StudioParams {
    fn default() -> Self {
        Self {
            values: StudioParamId::ALL.map(|id| id.spec().default),
        }
    }
}

impl StudioParams {
    /// Instantánea a partir de valores ya saneados (indexados por [`StudioParamId::index`]).
    pub const fn from_values(values: [f32; StudioParamId::COUNT]) -> Self {
        Self { values }
    }

    /// Valor de un parámetro.
    pub fn get(&self, id: StudioParamId) -> f32 {
        self.values
            .get(id.index())
            .copied()
            .unwrap_or(id.spec().default)
    }

    /// Fija un parámetro saneado (un valor no finito toma el valor por defecto).
    pub fn set(&mut self, id: StudioParamId, value: f32) {
        let spec = id.spec();
        if let Some(slot) = self.values.get_mut(id.index()) {
            *slot = spec.sanitize(value).unwrap_or(spec.default);
        }
    }

    /// `true` si el interruptor está encendido.
    pub fn is_on(&self, id: StudioParamId) -> bool {
        self.get(id) >= 0.5
    }

    /// `true` si la pista suena: MUTE gana; con algún SOLO, solo suenan las pistas con SOLO.
    pub fn is_audible(&self, track: TrackIndex) -> bool {
        if self.is_on(StudioParamId::mute(track)) {
            return false;
        }
        let any_solo = TrackIndex::all().any(|t| self.is_on(StudioParamId::solo(t)));
        !any_solo || self.is_on(StudioParamId::solo(track))
    }

    /// Tempo en BPM.
    pub fn tempo(&self) -> f32 {
        self.get(StudioParamId::TEMPO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn t(i: usize) -> TrackIndex {
        TrackIndex::new(i).unwrap_or_else(|| unreachable!())
    }

    #[test]
    fn ids_are_stable_unique_and_complete() {
        assert_eq!(StudioParamId::COUNT, 35);
        let keys: HashSet<_> = StudioParamId::ALL.iter().map(|id| id.key()).collect();
        assert_eq!(keys.len(), StudioParamId::COUNT);
        for (i, id) in StudioParamId::ALL.iter().enumerate() {
            assert_eq!(id.index(), i);
            assert_eq!(id.spec().id, *id);
            assert_eq!(StudioParamId::from_key(id.key()), Some(*id));
        }
        assert_eq!(StudioParamId::volume(t(2)).key(), "track3_volume");
        assert_eq!(StudioParamId::solo(t(7)).key(), "track8_solo");
        assert_eq!(StudioParamId::TEMPO.key(), "tempo");
    }

    #[test]
    fn specs_match_the_data_model() {
        let vol = StudioParamId::volume(t(0)).spec();
        assert_eq!((vol.min, vol.max, vol.default), (0.0, 2.0, 1.0));
        assert_eq!(vol.unit, Unit::Decibels);
        let pan = StudioParamId::pan(t(4)).spec();
        assert_eq!((pan.min, pan.max, pan.default), (-1.0, 1.0, 0.0));
        assert_eq!(StudioParamId::mute(t(1)).spec().kind, ParamKind::Toggle);
        let tempo = StudioParamId::TEMPO.spec();
        assert_eq!((tempo.min, tempo.max, tempo.default), (40.0, 300.0, 120.0));
        assert_eq!(StudioParamId::METRONOME.spec().kind, ParamKind::Toggle);
        assert!((StudioParamId::MASTER_VOLUME.spec().default - 0.8).abs() < f32::EPSILON);
    }

    #[test]
    fn mute_wins_and_solo_isolates() {
        let mut p = StudioParams::default();
        assert!(TrackIndex::all().all(|t| p.is_audible(t)));
        p.set(StudioParamId::solo(t(1)), 1.0);
        assert!(p.is_audible(t(1)));
        assert!(!p.is_audible(t(0)));
        p.set(StudioParamId::mute(t(1)), 1.0);
        assert!(!p.is_audible(t(1)), "MUTE gana a SOLO");
        p.set(StudioParamId::solo(t(1)), 0.0);
        assert!(p.is_audible(t(0)));
    }

    #[test]
    fn set_sanitizes() {
        let mut p = StudioParams::default();
        p.set(StudioParamId::TEMPO, 999.0);
        assert!((p.tempo() - 300.0).abs() < f32::EPSILON);
        p.set(StudioParamId::TEMPO, f32::NAN);
        assert!((p.tempo() - 120.0).abs() < f32::EPSILON);
    }
}
