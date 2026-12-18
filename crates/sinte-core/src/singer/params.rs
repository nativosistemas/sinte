//! Parámetros de Sinte Voz (`SingerParamId`, `SingerParams`): 24 con identificador estable
//! (data-model de la spec 022). Los de ADSR, efectos y salida comparten rango, curva y unidad con
//! la clave homónima de Sinte ([`ParamId`]).

use super::bank::EngineChoice;
use super::phones::{Dialect, Phone};
use crate::constants::{SINGER_DEFAULT_ATTACK_MS, SINGER_DEFAULT_RELEASE_MS};
use crate::params::{
    ChorusMode, EffectsParams, ParamId, ParamKind, ParamSpecOf, ParamTable, Taper, Unit,
    to_small_index,
};

/// Vocales que se pueden elegir en VOWEL, en orden de índice.
pub const VOWELS: [Phone; 5] = [Phone::A, Phone::E, Phone::I, Phone::O, Phone::U];

/// Etiqueta de una vocal de VOWEL.
const fn vowel_label(index: u8) -> Option<&'static str> {
    match index {
        0 => Some("A"),
        1 => Some("E"),
        2 => Some("I"),
        3 => Some("O"),
        4 => Some("U"),
        _ => None,
    }
}

/// Identificador estable de parámetro de la voz. El índice es la posición en
/// [`SingerParamId::ALL`]; los nuevos se añaden al final.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SingerParamId {
    /// Tensión de la glotis (0..1).
    Tension,
    /// Aire (0..1).
    Breath,
    /// Desplazamiento de los formantes (−0,5..0,5).
    Formant,
    /// Vocal que se canta sin letra.
    Vowel,
    /// Dialecto.
    Dialect,
    /// Profundidad del vibrato (cents).
    Vibrato,
    /// Velocidad del vibrato (Hz).
    VibRate,
    /// Retardo del vibrato (ms).
    VibDelay,
    /// Portamento (ms).
    Portamento,
    /// Sensibilidad a la velocidad (0..1).
    VelSens,
    /// Ataque de la envolvente (ms).
    Attack,
    /// Decay de la envolvente (ms).
    Decay,
    /// Sustain de la envolvente (0..1).
    Sustain,
    /// Release de la envolvente (ms).
    Release,
    /// Modo del chorus.
    ChorusMode,
    /// Tiempo del delay (ms).
    DelayTime,
    /// Realimentación del delay.
    DelayFeedback,
    /// Mezcla del delay.
    DelayMix,
    /// Tamaño de la reverb.
    ReverbSize,
    /// Amortiguación de la reverb.
    ReverbDamp,
    /// Mezcla de la reverb.
    ReverbMix,
    /// Volumen lineal.
    Volume,
    /// Panorama.
    Pan,
    /// Motor: formantes o banco de voz (spec 023).
    Engine,
}

impl SingerParamId {
    /// Número de parámetros.
    pub const COUNT: usize = 24;
    /// Todos los parámetros, en orden de índice.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Tension,
        Self::Breath,
        Self::Formant,
        Self::Vowel,
        Self::Dialect,
        Self::Vibrato,
        Self::VibRate,
        Self::VibDelay,
        Self::Portamento,
        Self::VelSens,
        Self::Attack,
        Self::Decay,
        Self::Sustain,
        Self::Release,
        Self::ChorusMode,
        Self::DelayTime,
        Self::DelayFeedback,
        Self::DelayMix,
        Self::ReverbSize,
        Self::ReverbDamp,
        Self::ReverbMix,
        Self::Volume,
        Self::Pan,
        Self::Engine,
    ];

    /// Índice estable (`< COUNT`).
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Clave estable para archivos y para el anfitrión. NUNCA se renombra.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Tension => "tension",
            Self::Breath => "breath",
            Self::Formant => "formant",
            Self::Vowel => "vowel",
            Self::Dialect => "dialect",
            Self::Vibrato => "vibrato",
            Self::VibRate => "vib_rate",
            Self::VibDelay => "vib_delay",
            Self::Portamento => "portamento",
            Self::VelSens => "vel_sens",
            Self::Engine => "engine",
            _ => match self.sinte() {
                Some(id) => id.key(),
                None => "",
            },
        }
    }

    /// Parámetro de Sinte con el que comparte clave, rango, curva y unidad.
    pub const fn sinte(self) -> Option<ParamId> {
        Some(match self {
            Self::Attack => ParamId::Attack,
            Self::Decay => ParamId::Decay,
            Self::Sustain => ParamId::Sustain,
            Self::Release => ParamId::Release,
            Self::ChorusMode => ParamId::ChorusMode,
            Self::DelayTime => ParamId::DelayTime,
            Self::DelayFeedback => ParamId::DelayFeedback,
            Self::DelayMix => ParamId::DelayMix,
            Self::ReverbSize => ParamId::ReverbSize,
            Self::ReverbDamp => ParamId::ReverbDamp,
            Self::ReverbMix => ParamId::ReverbMix,
            Self::Volume => ParamId::Volume,
            Self::Pan => ParamId::Pan,
            Self::Tension
            | Self::Breath
            | Self::Formant
            | Self::Vowel
            | Self::Dialect
            | Self::Vibrato
            | Self::VibRate
            | Self::VibDelay
            | Self::Portamento
            | Self::VelSens
            | Self::Engine => return None,
        })
    }

    /// Especificación del parámetro.
    pub fn spec(self) -> &'static SingerSpec {
        SPECS.get(self.index()).unwrap_or(&SPECS[0])
    }
}

/// Especificación de los parámetros de la voz.
pub type SingerSpec = ParamSpecOf<SingerParamId>;

impl ParamTable for SingerParamId {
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

    fn spec(self) -> &'static SingerSpec {
        Self::spec(self)
    }

    fn choice_label(self, index: u8) -> Option<&'static str> {
        match self {
            Self::Vowel => vowel_label(index),
            Self::Dialect => Dialect::from_index(index).map(Dialect::label),
            Self::Engine => match index {
                0 => Some("FORMANTES"),
                1 => Some("BANCO"),
                _ => None,
            },
            Self::ChorusMode => ChorusMode::from_index(index).map(ChorusMode::label),
            _ => None,
        }
    }
}

const fn own(
    id: SingerParamId,
    name: &'static str,
    range: (f32, f32, f32),
    kind: ParamKind,
    unit: Unit,
    taper: Taper,
) -> SingerSpec {
    SingerSpec {
        id,
        name,
        min: range.0,
        max: range.1,
        default: range.2,
        kind,
        unit,
        taper,
    }
}

const fn linear(
    id: SingerParamId,
    name: &'static str,
    range: (f32, f32, f32),
    unit: Unit,
) -> SingerSpec {
    own(id, name, range, ParamKind::Continuous, unit, Taper::Linear)
}

const fn shared(id: SingerParamId, sinte: ParamId, default: Option<f32>) -> SingerSpec {
    let s = sinte.spec();
    SingerSpec {
        id,
        name: s.name,
        min: s.min,
        max: s.max,
        default: match default {
            Some(d) => d,
            None => s.default,
        },
        kind: s.kind,
        unit: s.unit,
        taper: s.taper,
    }
}

type Id = SingerParamId;

static SPECS: [SingerSpec; SingerParamId::COUNT] = [
    linear(Id::Tension, "TENSION", (0.0, 1.0, 0.5), Unit::Percent),
    linear(Id::Breath, "BREATH", (0.0, 1.0, 0.1), Unit::Percent),
    linear(Id::Formant, "FORMANT", (-0.5, 0.5, 0.0), Unit::Percent),
    own(
        Id::Vowel,
        "VOWEL",
        (0.0, 4.0, 0.0),
        ParamKind::Choice,
        Unit::None,
        Taper::Linear,
    ),
    own(
        Id::Dialect,
        "DIALECT",
        (0.0, 1.0, 1.0),
        ParamKind::Choice,
        Unit::None,
        Taper::Linear,
    ),
    linear(Id::Vibrato, "VIBRATO", (0.0, 100.0, 30.0), Unit::Cents),
    linear(Id::VibRate, "VIB RATE", (3.0, 9.0, 5.5), Unit::Hertz),
    linear(
        Id::VibDelay,
        "VIB DELAY",
        (0.0, 1000.0, 300.0),
        Unit::Milliseconds,
    ),
    own(
        Id::Portamento,
        "PORTAMENTO",
        (0.0, 500.0, 60.0),
        ParamKind::Continuous,
        Unit::Milliseconds,
        Taper::Linear,
    ),
    linear(Id::VelSens, "VEL SENS", (0.0, 1.0, 0.5), Unit::Percent),
    shared(Id::Attack, ParamId::Attack, Some(SINGER_DEFAULT_ATTACK_MS)),
    shared(Id::Decay, ParamId::Decay, None),
    shared(Id::Sustain, ParamId::Sustain, Some(1.0)),
    shared(
        Id::Release,
        ParamId::Release,
        Some(SINGER_DEFAULT_RELEASE_MS),
    ),
    shared(Id::ChorusMode, ParamId::ChorusMode, None),
    shared(Id::DelayTime, ParamId::DelayTime, None),
    shared(Id::DelayFeedback, ParamId::DelayFeedback, None),
    shared(Id::DelayMix, ParamId::DelayMix, None),
    shared(Id::ReverbSize, ParamId::ReverbSize, None),
    shared(Id::ReverbDamp, ParamId::ReverbDamp, None),
    shared(Id::ReverbMix, ParamId::ReverbMix, None),
    shared(Id::Volume, ParamId::Volume, Some(0.8)),
    shared(Id::Pan, ParamId::Pan, None),
    own(
        Id::Engine,
        "ENGINE",
        (0.0, 1.0, 0.0),
        ParamKind::Choice,
        Unit::None,
        Taper::Linear,
    ),
];

/// Instantánea saneada de los parámetros de la voz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SingerParams {
    /// Tensión de la glotis 0..=1.
    pub tension: f32,
    /// Aire 0..=1.
    pub breath: f32,
    /// Desplazamiento de formantes −0,5..=0,5.
    pub formant: f32,
    /// Vocal que se canta sin letra.
    pub vowel: Phone,
    /// Dialecto.
    pub dialect: Dialect,
    /// Motor (spec 023).
    pub engine: EngineChoice,
    /// Profundidad del vibrato en cents.
    pub vibrato_cents: f32,
    /// Velocidad del vibrato en Hz.
    pub vib_rate_hz: f32,
    /// Retardo del vibrato en ms.
    pub vib_delay_ms: f32,
    /// Portamento en ms.
    pub portamento_ms: f32,
    /// Sensibilidad a la velocidad 0..=1.
    pub vel_sens: f32,
    /// Ataque en ms.
    pub attack_ms: f32,
    /// Decay en ms.
    pub decay_ms: f32,
    /// Sustain 0..=1.
    pub sustain: f32,
    /// Release en ms.
    pub release_ms: f32,
    /// Efectos (como Sinte).
    pub effects: EffectsParams,
    /// Volumen lineal.
    pub volume: f32,
    /// Panorama −1..=1.
    pub pan: f32,
}

impl Default for SingerParams {
    fn default() -> Self {
        Self::from_values(&default_values())
    }
}

/// Valores por defecto, por índice.
pub fn default_values() -> [f32; SingerParamId::COUNT] {
    SingerParamId::ALL.map(|id| id.spec().default)
}

impl SingerParams {
    /// Construye la instantánea desde valores crudos indexados por [`SingerParamId::index`].
    /// Cada valor se sanea; un valor no finito toma el valor por defecto. No reserva memoria.
    pub fn from_values(values: &[f32; SingerParamId::COUNT]) -> Self {
        let get = |id: SingerParamId| -> f32 {
            let spec = id.spec();
            values
                .get(id.index())
                .and_then(|v| spec.sanitize(*v).ok())
                .unwrap_or(spec.default)
        };
        let choice = |id: SingerParamId| to_small_index(get(id));
        Self {
            tension: get(Id::Tension),
            breath: get(Id::Breath),
            formant: get(Id::Formant),
            vowel: VOWELS
                .get(usize::from(choice(Id::Vowel)))
                .copied()
                .unwrap_or(Phone::A),
            dialect: Dialect::from_index(choice(Id::Dialect)).unwrap_or_default(),
            engine: EngineChoice::from_index(usize::from(choice(Id::Engine))),
            vibrato_cents: get(Id::Vibrato),
            vib_rate_hz: get(Id::VibRate),
            vib_delay_ms: get(Id::VibDelay),
            portamento_ms: get(Id::Portamento),
            vel_sens: get(Id::VelSens),
            attack_ms: get(Id::Attack),
            decay_ms: get(Id::Decay),
            sustain: get(Id::Sustain),
            release_ms: get(Id::Release),
            effects: EffectsParams {
                delay_ms: get(Id::DelayTime),
                delay_feedback: get(Id::DelayFeedback),
                delay_mix: get(Id::DelayMix),
                reverb_size: get(Id::ReverbSize),
                reverb_damp: get(Id::ReverbDamp),
                reverb_mix: get(Id::ReverbMix),
                chorus: ChorusMode::from_index(choice(Id::ChorusMode)).unwrap_or_default(),
            },
            volume: get(Id::Volume),
            pan: get(Id::Pan),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const KEYS: [&str; 24] = [
        "tension",
        "breath",
        "formant",
        "vowel",
        "dialect",
        "vibrato",
        "vib_rate",
        "vib_delay",
        "portamento",
        "vel_sens",
        "attack",
        "decay",
        "sustain",
        "release",
        "chorus_mode",
        "delay_time",
        "delay_feedback",
        "delay_mix",
        "reverb_size",
        "reverb_damp",
        "reverb_mix",
        "volume",
        "pan",
        "engine",
    ];

    #[test]
    fn ids_keys_and_specs_are_consistent() {
        assert_eq!(SingerParamId::ALL.len(), 24);
        let mut keys = HashSet::new();
        for (i, id) in SingerParamId::ALL.iter().enumerate() {
            assert_eq!(id.index(), i);
            assert_eq!(id.key(), KEYS[i]);
            assert!(keys.insert(id.key()));
            assert_eq!(id.spec().id, *id);
            assert_eq!(SingerParamId::from_key(id.key()), Some(*id));
            let spec = id.spec();
            assert!(
                spec.min <= spec.default && spec.default <= spec.max,
                "{id:?}"
            );
        }
    }

    #[test]
    fn shared_rows_copy_sinte() {
        for id in SingerParamId::ALL {
            if let Some(sinte) = id.sinte() {
                let (a, b) = (id.spec(), sinte.spec());
                assert!(
                    (a.min - b.min).abs() < f32::EPSILON && (a.max - b.max).abs() < f32::EPSILON
                );
                assert_eq!((a.unit, a.taper, a.kind), (b.unit, b.taper, b.kind));
            }
        }
        let d = SingerParams::default();
        assert!((d.release_ms - SINGER_DEFAULT_RELEASE_MS).abs() < f32::EPSILON);
        assert!((d.attack_ms - SINGER_DEFAULT_ATTACK_MS).abs() < f32::EPSILON);
        assert!((d.volume - 0.8).abs() < f32::EPSILON);
    }

    #[test]
    fn defaults_follow_the_data_model() {
        let d = SingerParams::default();
        assert_eq!(d.dialect, Dialect::Rioplatense);
        assert_eq!(d.vowel, Phone::A);
        assert!((d.tension - 0.5).abs() < f32::EPSILON);
        assert!((d.vibrato_cents - 30.0).abs() < f32::EPSILON);
        assert!((d.vib_rate_hz - 5.5).abs() < f32::EPSILON);
        assert!((d.portamento_ms - 60.0).abs() < f32::EPSILON);
    }

    #[test]
    fn choices_have_labels() {
        assert_eq!(SingerParamId::Vowel.choice_label(4), Some("U"));
        assert_eq!(SingerParamId::Dialect.choice_label(0), Some("NEUTRO"));
        assert_eq!(SingerParamId::Dialect.choice_label(1), Some("RIOPLATENSE"));
        let mut values = default_values();
        values[SingerParamId::Vowel.index()] = 3.0;
        values[SingerParamId::Dialect.index()] = 0.0;
        values[SingerParamId::Tension.index()] = f32::NAN;
        let p = SingerParams::from_values(&values);
        assert_eq!(p.vowel, Phone::O);
        assert_eq!(p.dialect, Dialect::Neutro);
        assert!((p.tension - 0.5).abs() < f32::EPSILON);
    }
}
