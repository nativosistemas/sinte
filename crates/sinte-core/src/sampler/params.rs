//! Parámetros del sampler (`SamplerParamId`, `SamplerParams`).
//!
//! 32 parámetros con identificador estable (data-model de la spec 014). Los del filtro, los
//! efectos, la envolvente y la salida comparten rango, curva y unidad con la clave homónima de
//! Sinte ([`ParamId`]); solo cambian algunos valores por defecto.

use crate::constants::{MAX_CUTOFF_HZ, SAMPLER_DEFAULT_RELEASE_MS};
use crate::events::Note;
use crate::params::{
    ChorusMode, EffectsParams, FilterParams, FilterType, ParamId, ParamKind, ParamSpecOf,
    ParamTable, Taper, Unit, to_semitones, to_small_index,
};

/// Modo de reproducción del sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayMode {
    /// Suena de START a END una vez.
    #[default]
    OneShot,
    /// Repite la zona LOOP START–LOOP END mientras la nota sigue pulsada.
    Loop,
}

impl PlayMode {
    /// Todos los modos en orden de índice.
    pub const ALL: [Self; 2] = [Self::OneShot, Self::Loop];

    /// Índice estable.
    pub const fn index(self) -> u8 {
        match self {
            Self::OneShot => 0,
            Self::Loop => 1,
        }
    }

    /// Modo a partir de su índice.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// Etiqueta corta para la GUI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::OneShot => "ONE-SHOT",
            Self::Loop => "LOOP",
        }
    }

    /// Clave estable en los presets (`"one_shot"` / `"loop"`).
    pub const fn key(self) -> &'static str {
        match self {
            Self::OneShot => "one_shot",
            Self::Loop => "loop",
        }
    }
}

/// Identificador estable de parámetro del sampler. El índice es la posición en
/// [`SamplerParamId::ALL`]; los nuevos se añaden al final.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SamplerParamId {
    /// Nota en la que el sample suena a su altura original.
    Root,
    /// Transposición en semitonos.
    Transpose,
    /// Afinación fina en cents.
    Fine,
    /// Inicio de la reproducción (fracción del sample).
    Start,
    /// Fin de la reproducción (fracción del sample).
    End,
    /// Modo de reproducción.
    Mode,
    /// Inicio del bucle (fracción del sample).
    LoopStart,
    /// Fin del bucle (fracción del sample).
    LoopEnd,
    /// Fundido cruzado del bucle (fracción del bucle).
    Crossfade,
    /// Ataque de la envolvente de amplitud (ms).
    Attack,
    /// Decay de la envolvente de amplitud (ms).
    Decay,
    /// Sustain de la envolvente de amplitud (0..1).
    Sustain,
    /// Release de la envolvente de amplitud (ms).
    Release,
    /// Sensibilidad a la velocidad (0..1).
    Velocity,
    /// Modo del filtro.
    FilterType,
    /// Frecuencia de corte (Hz).
    Cutoff,
    /// Resonancia (0..1).
    Resonance,
    /// Cantidad de envolvente del filtro (−1..1).
    FilterEnvAmount,
    /// Seguimiento de teclado del corte (0..1).
    KeyTrack,
    /// Ataque de la envolvente del filtro (ms).
    FilterAttack,
    /// Decay de la envolvente del filtro (ms).
    FilterDecay,
    /// Sustain de la envolvente del filtro (0..1).
    FilterSustain,
    /// Release de la envolvente del filtro (ms).
    FilterRelease,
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
}

impl SamplerParamId {
    /// Número de parámetros.
    pub const COUNT: usize = 32;
    /// Todos los parámetros, en orden de índice.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Root,
        Self::Transpose,
        Self::Fine,
        Self::Start,
        Self::End,
        Self::Mode,
        Self::LoopStart,
        Self::LoopEnd,
        Self::Crossfade,
        Self::Attack,
        Self::Decay,
        Self::Sustain,
        Self::Release,
        Self::Velocity,
        Self::FilterType,
        Self::Cutoff,
        Self::Resonance,
        Self::FilterEnvAmount,
        Self::KeyTrack,
        Self::FilterAttack,
        Self::FilterDecay,
        Self::FilterSustain,
        Self::FilterRelease,
        Self::ChorusMode,
        Self::DelayTime,
        Self::DelayFeedback,
        Self::DelayMix,
        Self::ReverbSize,
        Self::ReverbDamp,
        Self::ReverbMix,
        Self::Volume,
        Self::Pan,
    ];

    /// Índice estable (`< COUNT`).
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Clave estable para archivos y para el anfitrión. NUNCA se renombra.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Root => "root",
            Self::Transpose => "transpose",
            Self::Fine => "fine",
            Self::Start => "start",
            Self::End => "end",
            Self::Mode => "mode",
            Self::LoopStart => "loop_start",
            Self::LoopEnd => "loop_end",
            Self::Crossfade => "crossfade",
            Self::Velocity => "velocity",
            _ => match self.sinte() {
                Some(id) => id.key(),
                None => "",
            },
        }
    }

    /// Parámetro de Sinte con el que comparte clave, rango, curva y unidad.
    pub const fn sinte(self) -> Option<ParamId> {
        Some(match self {
            Self::Fine => ParamId::Fine,
            Self::Attack => ParamId::Attack,
            Self::Decay => ParamId::Decay,
            Self::Sustain => ParamId::Sustain,
            Self::Release => ParamId::Release,
            Self::FilterType => ParamId::FilterType,
            Self::Cutoff => ParamId::Cutoff,
            Self::Resonance => ParamId::Resonance,
            Self::FilterEnvAmount => ParamId::FilterEnvAmount,
            Self::KeyTrack => ParamId::KeyTrack,
            Self::FilterAttack => ParamId::FilterAttack,
            Self::FilterDecay => ParamId::FilterDecay,
            Self::FilterSustain => ParamId::FilterSustain,
            Self::FilterRelease => ParamId::FilterRelease,
            Self::ChorusMode => ParamId::ChorusMode,
            Self::DelayTime => ParamId::DelayTime,
            Self::DelayFeedback => ParamId::DelayFeedback,
            Self::DelayMix => ParamId::DelayMix,
            Self::ReverbSize => ParamId::ReverbSize,
            Self::ReverbDamp => ParamId::ReverbDamp,
            Self::ReverbMix => ParamId::ReverbMix,
            Self::Volume => ParamId::Volume,
            Self::Pan => ParamId::Pan,
            Self::Root
            | Self::Transpose
            | Self::Start
            | Self::End
            | Self::Mode
            | Self::LoopStart
            | Self::LoopEnd
            | Self::Crossfade
            | Self::Velocity => return None,
        })
    }

    /// Especificación del parámetro.
    pub fn spec(self) -> &'static SamplerSpec {
        SPECS.get(self.index()).unwrap_or(&SPECS[0])
    }
}

/// Especificación de los parámetros del sampler.
pub type SamplerSpec = ParamSpecOf<SamplerParamId>;

impl ParamTable for SamplerParamId {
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

    fn spec(self) -> &'static SamplerSpec {
        Self::spec(self)
    }

    fn choice_label(self, index: u8) -> Option<&'static str> {
        match self {
            Self::Mode => PlayMode::from_index(index).map(PlayMode::label),
            Self::FilterType => FilterType::from_index(index).map(FilterType::label),
            Self::ChorusMode => ChorusMode::from_index(index).map(ChorusMode::label),
            _ => None,
        }
    }
}

/// Especificación propia del sampler (curva lineal).
const fn own(
    id: SamplerParamId,
    name: &'static str,
    range: (f32, f32, f32),
    kind: ParamKind,
    unit: Unit,
) -> SamplerSpec {
    SamplerSpec {
        id,
        name,
        min: range.0,
        max: range.1,
        default: range.2,
        kind,
        unit,
        taper: Taper::Linear,
    }
}

/// Especificación copiada de la de Sinte (`sinte`), con el valor por defecto de Sinte.
const fn shared(id: SamplerParamId, sinte: ParamId) -> SamplerSpec {
    let s = sinte.spec();
    SamplerSpec {
        id,
        name: s.name,
        min: s.min,
        max: s.max,
        default: s.default,
        kind: s.kind,
        unit: s.unit,
        taper: s.taper,
    }
}

/// Como [`shared`], pero con un valor por defecto propio.
const fn shared_with_default(id: SamplerParamId, sinte: ParamId, default: f32) -> SamplerSpec {
    SamplerSpec {
        default,
        ..shared(id, sinte)
    }
}

#[allow(clippy::cast_precision_loss)]
const MODE_MAX: f32 = (PlayMode::ALL.len() - 1) as f32;

static SPECS: [SamplerSpec; SamplerParamId::COUNT] = [
    own(
        SamplerParamId::Root,
        "ROOT",
        (0.0, 127.0, 60.0),
        ParamKind::Stepped,
        Unit::Note,
    ),
    own(
        SamplerParamId::Transpose,
        "TRANSPOSE",
        (-24.0, 24.0, 0.0),
        ParamKind::Stepped,
        Unit::Semitones,
    ),
    shared(SamplerParamId::Fine, ParamId::Fine),
    own(
        SamplerParamId::Start,
        "START",
        (0.0, 1.0, 0.0),
        ParamKind::Continuous,
        Unit::Percent,
    ),
    own(
        SamplerParamId::End,
        "END",
        (0.0, 1.0, 1.0),
        ParamKind::Continuous,
        Unit::Percent,
    ),
    own(
        SamplerParamId::Mode,
        "MODE",
        (0.0, MODE_MAX, 0.0),
        ParamKind::Choice,
        Unit::None,
    ),
    own(
        SamplerParamId::LoopStart,
        "LOOP START",
        (0.0, 1.0, 0.0),
        ParamKind::Continuous,
        Unit::Percent,
    ),
    own(
        SamplerParamId::LoopEnd,
        "LOOP END",
        (0.0, 1.0, 1.0),
        ParamKind::Continuous,
        Unit::Percent,
    ),
    own(
        SamplerParamId::Crossfade,
        "XFADE",
        (0.0, 1.0, 0.1),
        ParamKind::Continuous,
        Unit::Percent,
    ),
    shared(SamplerParamId::Attack, ParamId::Attack),
    shared(SamplerParamId::Decay, ParamId::Decay),
    shared_with_default(SamplerParamId::Sustain, ParamId::Sustain, 1.0),
    shared_with_default(
        SamplerParamId::Release,
        ParamId::Release,
        SAMPLER_DEFAULT_RELEASE_MS,
    ),
    own(
        SamplerParamId::Velocity,
        "VELOCITY",
        (0.0, 1.0, 0.5),
        ParamKind::Continuous,
        Unit::Percent,
    ),
    shared(SamplerParamId::FilterType, ParamId::FilterType),
    shared_with_default(SamplerParamId::Cutoff, ParamId::Cutoff, MAX_CUTOFF_HZ),
    shared(SamplerParamId::Resonance, ParamId::Resonance),
    shared(SamplerParamId::FilterEnvAmount, ParamId::FilterEnvAmount),
    shared(SamplerParamId::KeyTrack, ParamId::KeyTrack),
    shared(SamplerParamId::FilterAttack, ParamId::FilterAttack),
    shared(SamplerParamId::FilterDecay, ParamId::FilterDecay),
    shared(SamplerParamId::FilterSustain, ParamId::FilterSustain),
    shared(SamplerParamId::FilterRelease, ParamId::FilterRelease),
    shared(SamplerParamId::ChorusMode, ParamId::ChorusMode),
    shared(SamplerParamId::DelayTime, ParamId::DelayTime),
    shared(SamplerParamId::DelayFeedback, ParamId::DelayFeedback),
    shared(SamplerParamId::DelayMix, ParamId::DelayMix),
    shared(SamplerParamId::ReverbSize, ParamId::ReverbSize),
    shared(SamplerParamId::ReverbDamp, ParamId::ReverbDamp),
    shared(SamplerParamId::ReverbMix, ParamId::ReverbMix),
    shared_with_default(SamplerParamId::Volume, ParamId::Volume, 0.8),
    shared(SamplerParamId::Pan, ParamId::Pan),
];

/// Reproducción: afinación, región y bucle. Las posiciones son fracciones `0..=1` del sample;
/// `SampleRegion` las convierte a frames y corrige el orden.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaybackParams {
    /// Nota en la que el sample suena a su altura original.
    pub root: Note,
    /// Transposición en semitonos (−24..=24).
    pub transpose_semitones: i8,
    /// Afinación fina en cents (−100..=100).
    pub fine_cents: f32,
    /// Inicio de la reproducción.
    pub start: f32,
    /// Fin de la reproducción.
    pub end: f32,
    /// Modo de reproducción.
    pub mode: PlayMode,
    /// Inicio del bucle.
    pub loop_start: f32,
    /// Fin del bucle.
    pub loop_end: f32,
    /// Fundido cruzado, fracción del bucle.
    pub crossfade: f32,
}

/// Envolvente de amplitud y sensibilidad a la velocidad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmpParams {
    /// Ataque en ms.
    pub attack_ms: f32,
    /// Decay en ms.
    pub decay_ms: f32,
    /// Sustain 0..=1.
    pub sustain: f32,
    /// Release en ms.
    pub release_ms: f32,
    /// Sensibilidad a la velocidad 0..=1.
    pub velocity: f32,
}

/// Instantánea saneada de todos los parámetros del sampler.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SamplerParams {
    /// Reproducción.
    pub playback: PlaybackParams,
    /// Amplitud.
    pub amp: AmpParams,
    /// Filtro (como Sinte).
    pub filter: FilterParams,
    /// Efectos (como Sinte).
    pub effects: EffectsParams,
    /// Volumen lineal 0..=1.
    pub volume: f32,
    /// Panorama −1..=1.
    pub pan: f32,
}

impl Default for SamplerParams {
    fn default() -> Self {
        Self::from_values(&default_values())
    }
}

/// Valores por defecto, por índice.
pub fn default_values() -> [f32; SamplerParamId::COUNT] {
    SamplerParamId::ALL.map(|id| id.spec().default)
}

impl SamplerParams {
    /// Construye la instantánea desde valores crudos indexados por [`SamplerParamId::index`].
    /// Cada valor se sanea; un valor no finito toma el valor por defecto. No reserva memoria.
    pub fn from_values(values: &[f32; SamplerParamId::COUNT]) -> Self {
        type Id = SamplerParamId;
        let get = |id: SamplerParamId| -> f32 {
            let spec = id.spec();
            values
                .get(id.index())
                .and_then(|v| spec.sanitize(*v).ok())
                .unwrap_or(spec.default)
        };
        Self {
            playback: PlaybackParams {
                root: Note::new(to_small_index(get(Id::Root))).unwrap_or(Note::LOWEST),
                transpose_semitones: to_semitones(get(Id::Transpose)),
                fine_cents: get(Id::Fine),
                start: get(Id::Start),
                end: get(Id::End),
                mode: PlayMode::from_index(to_small_index(get(Id::Mode))).unwrap_or_default(),
                loop_start: get(Id::LoopStart),
                loop_end: get(Id::LoopEnd),
                crossfade: get(Id::Crossfade),
            },
            amp: AmpParams {
                attack_ms: get(Id::Attack),
                decay_ms: get(Id::Decay),
                sustain: get(Id::Sustain),
                release_ms: get(Id::Release),
                velocity: get(Id::Velocity),
            },
            filter: FilterParams {
                filter_type: FilterType::from_index(to_small_index(get(Id::FilterType)))
                    .unwrap_or_default(),
                cutoff_hz: get(Id::Cutoff),
                resonance: get(Id::Resonance),
                env_amount: get(Id::FilterEnvAmount),
                key_track: get(Id::KeyTrack),
                attack_ms: get(Id::FilterAttack),
                decay_ms: get(Id::FilterDecay),
                sustain: get(Id::FilterSustain),
                release_ms: get(Id::FilterRelease),
            },
            effects: EffectsParams {
                delay_ms: get(Id::DelayTime),
                delay_feedback: get(Id::DelayFeedback),
                delay_mix: get(Id::DelayMix),
                reverb_size: get(Id::ReverbSize),
                reverb_damp: get(Id::ReverbDamp),
                reverb_mix: get(Id::ReverbMix),
                chorus: ChorusMode::from_index(to_small_index(get(Id::ChorusMode)))
                    .unwrap_or_default(),
            },
            volume: get(Id::Volume),
            pan: get(Id::Pan),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::DECLICK_ATTACK_MS;
    use std::collections::HashSet;

    const KEYS: [&str; 32] = [
        "root",
        "transpose",
        "fine",
        "start",
        "end",
        "mode",
        "loop_start",
        "loop_end",
        "crossfade",
        "attack",
        "decay",
        "sustain",
        "release",
        "velocity",
        "filter_type",
        "cutoff",
        "resonance",
        "filter_env_amount",
        "key_track",
        "filter_attack",
        "filter_decay",
        "filter_sustain",
        "filter_release",
        "chorus_mode",
        "delay_time",
        "delay_feedback",
        "delay_mix",
        "reverb_size",
        "reverb_damp",
        "reverb_mix",
        "volume",
        "pan",
    ];

    #[test]
    fn ids_follow_the_data_model_order() {
        assert_eq!(SamplerParamId::ALL.len(), 32);
        const { assert!(SamplerParamId::COUNT <= 64) };
        for (i, id) in SamplerParamId::ALL.iter().enumerate() {
            assert_eq!(id.index(), i);
            assert_eq!(id.spec().id, *id);
            assert_eq!(Some(id.key()), KEYS.get(i).copied(), "índice {i}");
        }
    }

    #[test]
    fn keys_are_unique_and_round_trip() {
        let keys: HashSet<_> = SamplerParamId::ALL.iter().map(|id| id.key()).collect();
        assert_eq!(keys.len(), SamplerParamId::COUNT);
        for id in SamplerParamId::ALL {
            assert_eq!(<SamplerParamId as ParamTable>::from_key(id.key()), Some(id));
            assert_eq!(
                <SamplerParamId as ParamTable>::from_index(id.index()),
                Some(id)
            );
        }
        assert_eq!(<SamplerParamId as ParamTable>::from_key("waveform"), None);
    }

    fn check(id: SamplerParamId, range: (f32, f32, f32), kind: ParamKind, unit: Unit) {
        let s = id.spec();
        assert_eq!((s.min, s.max, s.default), range, "{id:?}");
        assert_eq!(s.kind, kind, "{id:?}");
        assert_eq!(s.unit, unit, "{id:?}");
        assert_eq!(s.taper, Taper::Linear, "{id:?}");
    }

    #[test]
    fn own_specs_match_the_data_model() {
        use SamplerParamId as P;
        check(P::Root, (0.0, 127.0, 60.0), ParamKind::Stepped, Unit::Note);
        check(
            P::Transpose,
            (-24.0, 24.0, 0.0),
            ParamKind::Stepped,
            Unit::Semitones,
        );
        check(
            P::Fine,
            (-100.0, 100.0, 0.0),
            ParamKind::Continuous,
            Unit::Cents,
        );
        for (id, default) in [
            (P::Start, 0.0),
            (P::End, 1.0),
            (P::LoopStart, 0.0),
            (P::LoopEnd, 1.0),
            (P::Crossfade, 0.1),
            (P::Velocity, 0.5),
        ] {
            check(
                id,
                (0.0, 1.0, default),
                ParamKind::Continuous,
                Unit::Percent,
            );
        }
        check(P::Mode, (0.0, 1.0, 0.0), ParamKind::Choice, Unit::None);
    }

    #[test]
    fn shared_specs_match_sinte_except_own_defaults() {
        for id in SamplerParamId::ALL {
            let Some(sinte) = id.sinte() else { continue };
            let (mine, theirs) = (id.spec(), sinte.spec());
            assert_eq!(id.key(), sinte.key());
            assert_eq!(mine.name, theirs.name, "{id:?}");
            assert_eq!((mine.min, mine.max), (theirs.min, theirs.max), "{id:?}");
            assert_eq!(mine.kind, theirs.kind, "{id:?}");
            assert_eq!(mine.unit, theirs.unit, "{id:?}");
            assert_eq!(mine.taper, theirs.taper, "{id:?}");
            let expected = match id {
                SamplerParamId::Sustain => 1.0,
                SamplerParamId::Release => SAMPLER_DEFAULT_RELEASE_MS,
                SamplerParamId::Cutoff => MAX_CUTOFF_HZ,
                SamplerParamId::Volume => 0.8,
                _ => theirs.default,
            };
            assert!((mine.default - expected).abs() < f32::EPSILON, "{id:?}");
        }
        let attack = SamplerParamId::Attack.spec().default;
        assert!((attack - DECLICK_ATTACK_MS).abs() < f32::EPSILON);
    }

    #[test]
    fn choice_labels() {
        use SamplerParamId as P;
        assert_eq!(P::Mode.choice_label(0), Some("ONE-SHOT"));
        assert_eq!(P::Mode.choice_label(1), Some("LOOP"));
        assert_eq!(P::Mode.choice_label(2), None);
        assert_eq!(P::FilterType.choice_label(0), Some("LP"));
        assert_eq!(P::ChorusMode.choice_label(3), Some("I+II"));
        assert_eq!(P::Root.choice_label(0), None);
    }

    #[test]
    fn snapshot_sanitizes_and_types_values() {
        let defaults = SamplerParams::default();
        assert_eq!(defaults.playback.root.value(), 60);
        assert_eq!(defaults.playback.mode, PlayMode::OneShot);
        assert!((defaults.filter.cutoff_hz - MAX_CUTOFF_HZ).abs() < f32::EPSILON);

        let mut values = default_values();
        values[SamplerParamId::Root.index()] = 200.0;
        values[SamplerParamId::Transpose.index()] = -7.4;
        values[SamplerParamId::Mode.index()] = 1.0;
        values[SamplerParamId::Start.index()] = f32::NAN;
        values[SamplerParamId::Pan.index()] = -3.0;
        let p = SamplerParams::from_values(&values);
        assert_eq!(p.playback.root.value(), 127);
        assert_eq!(p.playback.transpose_semitones, -7);
        assert_eq!(p.playback.mode, PlayMode::Loop);
        assert!(p.playback.start.abs() < f32::EPSILON);
        assert!((p.pan + 1.0).abs() < f32::EPSILON);
    }
}
