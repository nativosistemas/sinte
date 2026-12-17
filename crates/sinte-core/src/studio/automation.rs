//! Automatización de parámetros (spec 011): carriles de puntos `(tick, valor)` por pista y
//! parámetro, interpolados linealmente. Se graban desde la GUI mientras se arrastra una perilla con
//! REC y el motor los aplica escribiendo el valor en el parámetro, salvo si se está editando.

use super::arrangement::TrackIndex;
use super::params::StudioParamId;
use super::shared::{StudioShared, TrackKind};
use crate::drums::DrumParamId;
use crate::params::{ParamId, ParamTable};
use crate::sampler::SamplerParamId;
use crate::singer::SingerParamId;

/// Parámetro automatizable de una pista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoTarget {
    /// Parámetro de sonido de Sinte.
    Synth(ParamId),
    /// Parámetro de Sinte Drums.
    Drums(DrumParamId),
    /// Parámetro de Sinte Sampler (spec 014).
    Sampler(SamplerParamId),
    /// Parámetro de Sinte Voz (spec 022).
    Singer(SingerParamId),
    /// VOLUME de la pista.
    Volume,
    /// PAN de la pista.
    Pan,
}

const SYNTH_PREFIX: &str = "sinte:";
const DRUMS_PREFIX: &str = "drums:";
const SAMPLER_PREFIX: &str = "sampler:";
const SINGER_PREFIX: &str = "voz:";
const VOLUME_KEY: &str = "mix:volume";
const PAN_KEY: &str = "mix:pan";

impl AutoTarget {
    /// Clave estable para el archivo de proyecto (`sinte:cutoff`, `drums:kick_tune`, `mix:pan`).
    pub fn key(self) -> String {
        match self {
            Self::Synth(id) => format!("{SYNTH_PREFIX}{}", id.key()),
            Self::Drums(id) => format!("{DRUMS_PREFIX}{}", id.key()),
            Self::Sampler(id) => format!("{SAMPLER_PREFIX}{}", id.key()),
            Self::Singer(id) => format!("{SINGER_PREFIX}{}", id.key()),
            Self::Volume => VOLUME_KEY.to_owned(),
            Self::Pan => PAN_KEY.to_owned(),
        }
    }

    /// Destino a partir de su clave.
    pub fn from_key(key: &str) -> Option<Self> {
        if let Some(param) = key.strip_prefix(SYNTH_PREFIX) {
            return <ParamId as ParamTable>::from_key(param).map(Self::Synth);
        }
        if let Some(param) = key.strip_prefix(DRUMS_PREFIX) {
            return <DrumParamId as ParamTable>::from_key(param).map(Self::Drums);
        }
        if let Some(param) = key.strip_prefix(SAMPLER_PREFIX) {
            return <SamplerParamId as ParamTable>::from_key(param).map(Self::Sampler);
        }
        if let Some(param) = key.strip_prefix(SINGER_PREFIX) {
            return <SingerParamId as ParamTable>::from_key(param).map(Self::Singer);
        }
        match key {
            VOLUME_KEY => Some(Self::Volume),
            PAN_KEY => Some(Self::Pan),
            _ => None,
        }
    }

    /// `true` si el destino existe en una pista de ese tipo.
    pub const fn fits(self, kind: TrackKind) -> bool {
        matches!(
            (self, kind),
            (Self::Synth(_), TrackKind::Sinte)
                | (Self::Drums(_), TrackKind::Drums)
                | (Self::Sampler(_), TrackKind::Sampler)
                | (Self::Singer(_), TrackKind::Singer)
                | (Self::Volume | Self::Pan, _)
        )
    }

    /// Todos los destinos de una pista de ese tipo.
    pub fn for_kind(kind: TrackKind) -> impl Iterator<Item = Self> {
        let sound: Vec<Self> = match kind {
            TrackKind::Sinte => ParamId::ALL.iter().copied().map(Self::Synth).collect(),
            TrackKind::Drums => DrumParamId::ALL.iter().copied().map(Self::Drums).collect(),
            TrackKind::Sampler => SamplerParamId::ALL
                .iter()
                .copied()
                .map(Self::Sampler)
                .collect(),
            TrackKind::Singer => SingerParamId::ALL
                .iter()
                .copied()
                .map(Self::Singer)
                .collect(),
        };
        sound.into_iter().chain([Self::Volume, Self::Pan])
    }

    fn mix_id(self, track: TrackIndex) -> Option<StudioParamId> {
        match self {
            Self::Volume => Some(StudioParamId::volume(track)),
            Self::Pan => Some(StudioParamId::pan(track)),
            _ => None,
        }
    }

    /// Valor saneado al rango del parámetro (un valor no finito da su valor por defecto).
    pub fn sanitize(self, value: f32) -> f32 {
        let (sanitized, default) = match self {
            Self::Synth(id) => (id.spec().sanitize(value), id.spec().default),
            Self::Drums(id) => (id.spec().sanitize(value), id.spec().default),
            Self::Sampler(id) => (id.spec().sanitize(value), id.spec().default),
            Self::Singer(id) => (id.spec().sanitize(value), id.spec().default),
            Self::Volume | Self::Pan => {
                let id = self
                    .mix_id(TrackIndex::default())
                    .unwrap_or(StudioParamId::TEMPO);
                (id.spec().sanitize(value), id.spec().default)
            }
        };
        sanitized.unwrap_or(default)
    }

    /// Valor normalizado `0..1` (para dibujar el carril).
    pub fn normalize(self, value: f32) -> f32 {
        match self {
            Self::Synth(id) => id.spec().normalize(value),
            Self::Drums(id) => id.spec().normalize(value),
            Self::Sampler(id) => id.spec().normalize(value),
            Self::Singer(id) => id.spec().normalize(value),
            Self::Volume | Self::Pan => self
                .mix_id(TrackIndex::default())
                .map_or(0.0, |id| id.spec().normalize(value)),
        }
    }

    /// Valor actual del parámetro en el estudio.
    pub fn get(self, shared: &StudioShared, track: TrackIndex) -> f32 {
        let slot = shared.slot(track);
        match self {
            Self::Synth(id) => slot.synth.get(id),
            Self::Drums(id) => slot.drums.params.get(id),
            Self::Sampler(id) => slot.sampler.params.get(id),
            Self::Singer(id) => slot.singer.params.get(id),
            Self::Volume | Self::Pan => self.mix_id(track).map_or(0.0, |id| shared.params.get(id)),
        }
    }

    /// `true` mientras el usuario arrastra ese control.
    pub fn is_editing(self, shared: &StudioShared, track: TrackIndex) -> bool {
        let slot = shared.slot(track);
        match self {
            Self::Synth(id) => slot.synth.is_editing(id),
            Self::Drums(id) => slot.drums.params.is_editing(id),
            Self::Sampler(id) => slot.sampler.params.is_editing(id),
            Self::Singer(id) => slot.singer.params.is_editing(id),
            Self::Volume | Self::Pan => self
                .mix_id(track)
                .is_some_and(|id| shared.params.is_editing(id)),
        }
    }

    /// Escribe el valor en el parámetro (RT: atómicos, sin reservas).
    pub fn set(self, shared: &StudioShared, track: TrackIndex, value: f32) {
        let slot = shared.slot(track);
        // Un error solo puede venir de un valor no finito: se ignora.
        let _ = match self {
            Self::Synth(id) => slot.synth.set(id, value),
            Self::Drums(id) => slot.drums.params.set(id, value),
            Self::Sampler(id) => slot.sampler.params.set(id, value),
            Self::Singer(id) => slot.singer.params.set(id, value),
            Self::Volume | Self::Pan => match self.mix_id(track) {
                Some(id) => shared.params.set(id, value),
                None => Ok(value),
            },
        };
    }
}

/// Punto de automatización.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoPoint {
    /// Posición (ticks).
    pub tick: u64,
    /// Valor del parámetro (saneado).
    pub value: f32,
}

impl Eq for AutoPoint {}

/// Carril: los puntos de un parámetro de una pista, ordenados por posición.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lane {
    /// Pista.
    pub track: TrackIndex,
    /// Parámetro.
    pub target: AutoTarget,
    /// Puntos ordenados por `tick` (sin repetidos).
    pub points: Vec<AutoPoint>,
}

/// Valor de un carril en `tick`: interpolación lineal; antes del primer punto, el primero; tras el
/// último, el último. `None` sin puntos. RT: búsqueda binaria, sin reservas.
pub fn value_at(points: &[AutoPoint], tick: u64) -> Option<f32> {
    let after = points.partition_point(|p| p.tick <= tick);
    let next = points.get(after);
    let Some(previous) = after.checked_sub(1).and_then(|i| points.get(i)) else {
        return next.map(|p| p.value);
    };
    let Some(next) = next else {
        return Some(previous.value);
    };
    // Distancias ≤ 2²¹ ticks: exactas en `f64`.
    #[allow(clippy::cast_precision_loss)]
    let t = (tick - previous.tick) as f64 / (next.tick - previous.tick) as f64;
    // `t ∈ [0, 1)`: la conversión a `f32` no pierde nada relevante.
    #[allow(clippy::cast_possible_truncation)]
    let t = t as f32;
    Some(previous.value + (next.value - previous.value) * t)
}

/// Sustituye en `points` el tramo que cubre `recorded` (de su primer a su último tick) por
/// `recorded`. Ambas listas ordenadas; el resultado también.
pub fn replace_span(points: &mut Vec<AutoPoint>, recorded: &[AutoPoint]) {
    let (Some(first), Some(last)) = (recorded.first(), recorded.last()) else {
        return;
    };
    let (from, to) = (first.tick, last.tick);
    points.retain(|p| p.tick < from || p.tick > to);
    let at = points.partition_point(|p| p.tick < from);
    points.splice(at..at, recorded.iter().copied());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::EngineMetrics;
    use std::sync::Arc;

    fn p(tick: u64, value: f32) -> AutoPoint {
        AutoPoint { tick, value }
    }

    #[test]
    fn keys_round_trip() {
        for target in TrackKind::ALL.into_iter().flat_map(AutoTarget::for_kind) {
            assert_eq!(
                AutoTarget::from_key(&target.key()),
                Some(target),
                "{}",
                target.key()
            );
        }
        assert_eq!(AutoTarget::Synth(ParamId::Cutoff).key(), "sinte:cutoff");
        assert_eq!(
            AutoTarget::Sampler(SamplerParamId::LoopEnd).key(),
            "sampler:loop_end"
        );
        assert_eq!(AutoTarget::from_key("sinte:nada"), None);
        assert_eq!(AutoTarget::from_key("mix:tempo"), None);
    }

    #[test]
    fn targets_fit_their_kind() {
        assert!(AutoTarget::Synth(ParamId::Cutoff).fits(TrackKind::Sinte));
        assert!(!AutoTarget::Synth(ParamId::Cutoff).fits(TrackKind::Drums));
        assert!(AutoTarget::Pan.fits(TrackKind::Drums));
        assert!(AutoTarget::Sampler(SamplerParamId::Root).fits(TrackKind::Sampler));
        assert!(!AutoTarget::Sampler(SamplerParamId::Root).fits(TrackKind::Sinte));
        assert_eq!(
            AutoTarget::for_kind(TrackKind::Sinte).count(),
            ParamId::COUNT + 2
        );
    }

    #[test]
    fn interpolation_holds_the_ends() {
        let points = [p(100, 0.0), p(200, 1.0), p(300, 0.5)];
        assert_eq!(value_at(&[], 5), None);
        assert_eq!(value_at(&points, 0), Some(0.0));
        assert_eq!(value_at(&points, 100), Some(0.0));
        assert!((value_at(&points, 150).unwrap() - 0.5).abs() < 1e-6);
        assert_eq!(value_at(&points, 200), Some(1.0));
        assert!((value_at(&points, 250).unwrap() - 0.75).abs() < 1e-6);
        assert_eq!(value_at(&points, 9_999), Some(0.5));
    }

    #[test]
    fn recording_replaces_only_its_span() {
        let mut points = vec![p(0, 0.1), p(100, 0.2), p(200, 0.3), p(300, 0.4)];
        replace_span(&mut points, &[p(90, 0.9), p(210, 0.8)]);
        let ticks: Vec<u64> = points.iter().map(|p| p.tick).collect();
        assert_eq!(ticks, vec![0, 90, 210, 300]);
        replace_span(&mut points, &[]);
        assert_eq!(points.len(), 4);
    }

    #[test]
    fn get_set_and_editing_reach_the_right_store() {
        let shared = StudioShared::new(Arc::new(EngineMetrics::new()));
        let t = TrackIndex::new(2).unwrap();
        let cutoff = AutoTarget::Synth(ParamId::Cutoff);
        cutoff.set(&shared, t, 777.0);
        assert!((cutoff.get(&shared, t) - 777.0).abs() < 1e-3);
        AutoTarget::Pan.set(&shared, t, -0.5);
        assert!((shared.params.get(StudioParamId::pan(t)) + 0.5).abs() < 1e-6);
        assert!(!cutoff.is_editing(&shared, t));
        shared.slot(t).synth.begin_edit(ParamId::Cutoff);
        assert!(cutoff.is_editing(&shared, t));
        assert!((AutoTarget::Volume.sanitize(9.0) - 2.0).abs() < 1e-6);
    }
}
