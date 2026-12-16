//! Definición de parámetros de usuario (ver `data-model.md`).

use crate::constants::{
    DECLICK_ATTACK_MS, DECLICK_RELEASE_MS, DEFAULT_DECAY_MS, DEFAULT_FILTER_RELEASE_MS,
    MAX_ATTACK_MS, MAX_CUTOFF_HZ, MAX_DECAY_MS, MAX_RELEASE_MS, MIN_CUTOFF_HZ, MIN_DECAY_MS,
};
use crate::constants::{DEFAULT_DELAY_MS, MAX_DELAY_FEEDBACK, MAX_DELAY_MS, MIN_DELAY_MS};
use crate::constants::{
    DEFAULT_LFO_RATE_HZ, MAX_LFO_PITCH_CENTS, MAX_LFO_RATE_HZ, MIN_LFO_RATE_HZ,
};
use crate::constants::{DEFAULT_PLUCK_TONE, MIN_PULSE_DUTY, PULSE_DUTY_CYCLE};
use thiserror::Error;

/// Forma de onda del LFO.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LfoWave {
    /// Senoidal.
    #[default]
    Sine,
    /// Triangular.
    Triangle,
    /// Cuadrada.
    Square,
    /// Sierra descendente.
    Saw,
    /// Muestreo y retención: un valor aleatorio por ciclo.
    SampleHold,
}

impl LfoWave {
    /// Todas las formas en orden de índice.
    pub const ALL: [Self; 5] = [
        Self::Sine,
        Self::Triangle,
        Self::Square,
        Self::Saw,
        Self::SampleHold,
    ];

    /// Índice estable.
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// Forma a partir de su índice.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// Etiqueta corta para la GUI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sine => "SIN",
            Self::Triangle => "TRI",
            Self::Square => "SQR",
            Self::Saw => "SAW",
            Self::SampleHold => "S&H",
        }
    }
}

/// Modo del filtro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterType {
    /// Paso bajo (12 dB/oct).
    #[default]
    LowPass,
    /// Paso banda (normalizado: ganancia de pico 1).
    BandPass,
    /// Paso alto (12 dB/oct).
    HighPass,
}

impl FilterType {
    /// Todos los modos en orden de índice.
    pub const ALL: [Self; 3] = [Self::LowPass, Self::BandPass, Self::HighPass];

    /// Índice estable del modo.
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// Modo a partir de su índice.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// Etiqueta corta para la GUI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::LowPass => "LP",
            Self::BandPass => "BP",
            Self::HighPass => "HP",
        }
    }
}

/// Forma de onda del oscilador.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Waveform {
    /// Senoidal.
    #[default]
    Sine,
    /// Triangular.
    Triangle,
    /// Cuadrada (50 %).
    Square,
    /// Pulso (ancho PW, 25 % por defecto).
    Pulse,
    /// Diente de sierra.
    Saw,
    /// Ruido blanco.
    Noise,
    /// Sierra y pulso a la vez, como el Juno (spec 012).
    SawPulse,
    /// Cuerda pulsada, Karplus-Strong (spec 021).
    Pluck,
}

impl Waveform {
    /// Todas las formas de onda en orden de índice.
    pub const ALL: [Self; 8] = [
        Self::Sine,
        Self::Triangle,
        Self::Square,
        Self::Pulse,
        Self::Saw,
        Self::Noise,
        Self::SawPulse,
        Self::Pluck,
    ];

    /// Índice estable de la forma de onda.
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// Forma de onda a partir de su índice.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// Nombre legible.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sine => "Sine",
            Self::Triangle => "Triangle",
            Self::Square => "Square",
            Self::Pulse => "Pulse",
            Self::Saw => "Saw",
            Self::Noise => "Noise",
            Self::SawPulse => "Saw+Pulse",
            Self::Pluck => "Pluck",
        }
    }
}

/// Modo de voces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VoiceMode {
    /// Una voz, prioridad a la última nota y legato.
    Mono,
    /// Hasta `MAX_VOICES` notas a la vez.
    #[default]
    Poly,
}

impl VoiceMode {
    /// Etiqueta corta para la GUI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Mono => "MONO",
            Self::Poly => "POLY",
        }
    }
}

/// Modo del chorus (spec 012), como los botones del Juno.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChorusMode {
    /// Apagado.
    #[default]
    Off,
    /// Modo I: lento y suave.
    One,
    /// Modo II: algo más rápido y profundo.
    Two,
    /// Modos I + II: vibrato rápido y poco profundo.
    Both,
}

impl ChorusMode {
    /// Todos los modos en orden de índice.
    pub const ALL: [Self; 4] = [Self::Off, Self::One, Self::Two, Self::Both];

    /// Índice estable.
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// Modo a partir de su índice.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// Etiqueta corta para la GUI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::One => "I",
            Self::Two => "II",
            Self::Both => "I+II",
        }
    }
}

/// Identificador estable de parámetro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParamId {
    /// Forma de onda.
    Waveform,
    /// Inversión de polaridad.
    Invert,
    /// Afinación gruesa (semitonos).
    Coarse,
    /// Afinación fina (cents).
    Fine,
    /// Desafinación estéreo (cents).
    Detune,
    /// Desfase de fase (ciclos).
    PhaseOffset,
    /// Desfase de fase del canal derecho (ciclos).
    StereoPhase,
    /// Aleatoriedad de fase inicial.
    PhaseRand,
    /// Panorama.
    Pan,
    /// Volumen lineal.
    Volume,
    /// Tiempo de release de la envolvente (ms).
    Release,
    /// Tiempo de ataque de la envolvente (ms).
    Attack,
    /// Tiempo de decay de la envolvente (ms).
    Decay,
    /// Nivel de sustain de la envolvente (0..1).
    Sustain,
    /// Modo del filtro (LP / BP / HP).
    FilterType,
    /// Frecuencia de corte del filtro (Hz).
    Cutoff,
    /// Resonancia del filtro (0..1).
    Resonance,
    /// Cantidad bipolar de la envolvente del filtro (−1..1).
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
    /// Modo de voces (0 = MONO, 1 = POLY).
    VoiceMode,
    /// Forma del LFO.
    LfoWave,
    /// Velocidad del LFO (Hz).
    LfoRate,
    /// Profundidad del vibrato (cents).
    LfoPitch,
    /// Profundidad del trémolo (0..1).
    LfoAmp,
    /// Profundidad del LFO sobre el corte (0..1).
    LfoFilter,
    /// Tiempo del delay (ms).
    DelayTime,
    /// Realimentación del delay (0..0,9).
    DelayFeedback,
    /// Mezcla del delay (0..1).
    DelayMix,
    /// Tamaño de la reverb (0..1).
    ReverbSize,
    /// Amortiguación de la reverb (0..1).
    ReverbDamp,
    /// Mezcla de la reverb (0..1).
    ReverbMix,
    /// Nivel del sub-oscilador (0..1).
    SubLevel,
    /// Ancho del pulso (ciclo de trabajo de la onda PULSE).
    PulseWidth,
    /// Profundidad del LFO sobre el ancho del pulso (0..1).
    LfoPwm,
    /// Modo del chorus.
    ChorusMode,
    /// Carácter de la cuerda pulsada: brillo y caída (0..1, spec 021).
    PluckTone,
}

impl ParamId {
    /// Número de parámetros.
    pub const COUNT: usize = 40;
    /// Todos los parámetros, en orden de índice.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Waveform,
        Self::Invert,
        Self::Coarse,
        Self::Fine,
        Self::Detune,
        Self::PhaseOffset,
        Self::StereoPhase,
        Self::PhaseRand,
        Self::Pan,
        Self::Volume,
        Self::Release,
        Self::Attack,
        Self::Decay,
        Self::Sustain,
        Self::FilterType,
        Self::Cutoff,
        Self::Resonance,
        Self::FilterEnvAmount,
        Self::KeyTrack,
        Self::FilterAttack,
        Self::FilterDecay,
        Self::FilterSustain,
        Self::FilterRelease,
        Self::VoiceMode,
        Self::LfoWave,
        Self::LfoRate,
        Self::LfoPitch,
        Self::LfoAmp,
        Self::LfoFilter,
        Self::DelayTime,
        Self::DelayFeedback,
        Self::DelayMix,
        Self::ReverbSize,
        Self::ReverbDamp,
        Self::ReverbMix,
        Self::SubLevel,
        Self::PulseWidth,
        Self::LfoPwm,
        Self::ChorusMode,
        Self::PluckTone,
    ];

    /// Índice estable (`< COUNT`).
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Clave estable para archivos (presets). NUNCA se renombra: los archivos guardados
    /// dependen de ella.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Waveform => "waveform",
            Self::Invert => "invert",
            Self::Coarse => "coarse",
            Self::Fine => "fine",
            Self::Detune => "detune",
            Self::PhaseOffset => "phase_offset",
            Self::StereoPhase => "stereo_phase",
            Self::PhaseRand => "phase_rand",
            Self::Pan => "pan",
            Self::Volume => "volume",
            Self::Release => "release",
            Self::Attack => "attack",
            Self::Decay => "decay",
            Self::Sustain => "sustain",
            Self::FilterType => "filter_type",
            Self::Cutoff => "cutoff",
            Self::Resonance => "resonance",
            Self::FilterEnvAmount => "filter_env_amount",
            Self::KeyTrack => "key_track",
            Self::FilterAttack => "filter_attack",
            Self::FilterDecay => "filter_decay",
            Self::FilterSustain => "filter_sustain",
            Self::FilterRelease => "filter_release",
            Self::VoiceMode => "voice_mode",
            Self::LfoWave => "lfo_wave",
            Self::LfoRate => "lfo_rate",
            Self::LfoPitch => "lfo_pitch",
            Self::LfoAmp => "lfo_amp",
            Self::LfoFilter => "lfo_filter",
            Self::DelayTime => "delay_time",
            Self::DelayFeedback => "delay_feedback",
            Self::DelayMix => "delay_mix",
            Self::ReverbSize => "reverb_size",
            Self::ReverbDamp => "reverb_damp",
            Self::ReverbMix => "reverb_mix",
            Self::SubLevel => "sub_level",
            Self::PulseWidth => "pulse_width",
            Self::LfoPwm => "lfo_pwm",
            Self::ChorusMode => "chorus_mode",
            Self::PluckTone => "pluck_tone",
        }
    }

    /// Parámetro a partir de su clave estable.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.key() == key)
    }

    /// Especificación del parámetro.
    pub const fn spec(self) -> &'static ParamSpec {
        match self {
            Self::Waveform => &WAVEFORM,
            Self::Invert => &INVERT,
            Self::Coarse => &COARSE,
            Self::Fine => &FINE,
            Self::Detune => &DETUNE,
            Self::PhaseOffset => &PHASE_OFFSET,
            Self::StereoPhase => &STEREO_PHASE,
            Self::PhaseRand => &PHASE_RAND,
            Self::Pan => &PAN,
            Self::Volume => &VOLUME,
            Self::Release => &RELEASE,
            Self::Attack => &ATTACK,
            Self::Decay => &DECAY,
            Self::Sustain => &SUSTAIN,
            Self::FilterType => &FILTER_TYPE,
            Self::Cutoff => &CUTOFF,
            Self::Resonance => &RESONANCE,
            Self::FilterEnvAmount => &FILTER_ENV_AMOUNT,
            Self::KeyTrack => &KEY_TRACK,
            Self::FilterAttack => &FILTER_ATTACK,
            Self::FilterDecay => &FILTER_DECAY,
            Self::FilterSustain => &FILTER_SUSTAIN,
            Self::FilterRelease => &FILTER_RELEASE,
            Self::VoiceMode => &VOICE_MODE,
            Self::LfoWave => &LFO_WAVE,
            Self::LfoRate => &LFO_RATE,
            Self::LfoPitch => &LFO_PITCH,
            Self::LfoAmp => &LFO_AMP,
            Self::LfoFilter => &LFO_FILTER,
            Self::DelayTime => &DELAY_TIME,
            Self::DelayFeedback => &DELAY_FEEDBACK,
            Self::DelayMix => &DELAY_MIX,
            Self::ReverbSize => &REVERB_SIZE,
            Self::ReverbDamp => &REVERB_DAMP,
            Self::ReverbMix => &REVERB_MIX,
            Self::SubLevel => &SUB_LEVEL,
            Self::PulseWidth => &PULSE_WIDTH,
            Self::LfoPwm => &LFO_PWM,
            Self::ChorusMode => &CHORUS_MODE,
            Self::PluckTone => &PLUCK_TONE,
        }
    }
}

/// Naturaleza del valor de un parámetro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    /// Valor real continuo.
    Continuous,
    /// Entero (se redondea).
    Stepped,
    /// Booleano 0/1.
    Toggle,
    /// Elección entre opciones indexadas.
    Choice,
}

/// Unidad de presentación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// Sin unidad.
    None,
    /// Semitonos.
    Semitones,
    /// Cents.
    Cents,
    /// Porcentaje de un rango 0..1.
    Percent,
    /// Ganancia lineal mostrada en dB.
    Decibels,
    /// Panorama L/C/R.
    Pan,
    /// Milisegundos (se muestran en s a partir de 1000 ms).
    Milliseconds,
    /// Hercios (se muestran en kHz a partir de 1000 Hz).
    Hertz,
    /// Tempo en pulsos por minuto (spec 009).
    Bpm,
    /// Nota MIDI, mostrada con su nombre (C4 = 60; spec 014).
    Note,
}

/// Curva del control: cómo se reparte el rango sobre el recorrido normalizado `0..1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taper {
    /// Lineal.
    Linear,
    /// Logarítmica (requiere `min > 0`): más resolución en los valores bajos.
    Logarithmic,
}

/// Error al asignar un parámetro.
#[derive(Debug, Error, PartialEq, Eq, Clone, Copy)]
pub enum ParamError {
    /// El valor no es finito (`NaN` o `inf`).
    #[error("el valor del parámetro no es finito")]
    NotFinite,
}

/// Conjunto cerrado de parámetros con especificación estática (spec 009, research R2).
///
/// Lo implementan los parámetros de Sinte ([`ParamId`]) y los de la caja de ritmos. Contrato:
/// `index()` es estable y está en `0..COUNT`, `all()[i].index() == i`, y `key()` es única.
pub trait ParamTable: Copy + Eq + std::fmt::Debug + Send + Sync + 'static {
    /// Número de parámetros (≤ 64: la máscara de edición reserva un bit por parámetro).
    const COUNT: usize;
    /// Todos los parámetros, en orden de índice.
    fn all() -> &'static [Self];
    /// Índice estable (`< COUNT`).
    fn index(self) -> usize;
    /// Clave estable para archivos.
    fn key(self) -> &'static str;
    /// Especificación del parámetro.
    fn spec(self) -> &'static ParamSpecOf<Self>;
    /// Etiqueta de la opción `index` de un parámetro de tipo [`ParamKind::Choice`].
    fn choice_label(self, index: u8) -> Option<&'static str>;
    /// Parámetro a partir de su clave estable.
    fn from_key(key: &str) -> Option<Self> {
        Self::all().iter().copied().find(|id| id.key() == key)
    }
    /// Parámetro a partir de su índice.
    fn from_index(index: usize) -> Option<Self> {
        Self::all().get(index).copied()
    }
}

impl ParamTable for ParamId {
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

    fn spec(self) -> &'static ParamSpec {
        Self::spec(self)
    }

    fn choice_label(self, index: u8) -> Option<&'static str> {
        match self {
            Self::Waveform => Waveform::from_index(index).map(Waveform::label),
            Self::FilterType => FilterType::from_index(index).map(FilterType::label),
            Self::LfoWave => LfoWave::from_index(index).map(LfoWave::label),
            Self::ChorusMode => ChorusMode::from_index(index).map(ChorusMode::label),
            _ => None,
        }
    }
}

/// Especificación de los parámetros de Sinte.
pub type ParamSpec = ParamSpecOf<ParamId>;

/// Especificación de un parámetro: rango, valor por defecto, tipo y unidad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamSpecOf<Id> {
    /// Identificador.
    pub id: Id,
    /// Etiqueta corta para la GUI.
    pub name: &'static str,
    /// Valor mínimo.
    pub min: f32,
    /// Valor máximo.
    pub max: f32,
    /// Valor por defecto.
    pub default: f32,
    /// Tipo de valor.
    pub kind: ParamKind,
    /// Unidad de presentación.
    pub unit: Unit,
    /// Curva del control.
    pub taper: Taper,
}

impl<Id> ParamSpecOf<Id> {
    /// Valida y normaliza un valor: rechaza no finitos, redondea discretos y satura al rango.
    ///
    /// # Errors
    /// [`ParamError::NotFinite`] si `value` es `NaN` o infinito.
    pub fn sanitize(&self, value: f32) -> Result<f32, ParamError> {
        if !value.is_finite() {
            return Err(ParamError::NotFinite);
        }
        let value = match self.kind {
            ParamKind::Continuous => value,
            ParamKind::Stepped | ParamKind::Toggle | ParamKind::Choice => value.round(),
        };
        Ok(value.clamp(self.min, self.max))
    }

    /// `true` si la curva logarítmica es aplicable (rango positivo y no vacío).
    fn is_logarithmic(&self) -> bool {
        self.taper == Taper::Logarithmic && self.min > 0.0 && self.max > self.min
    }

    /// Valor en `[0, 1]` relativo al rango (según la curva).
    pub fn normalize(&self, value: f32) -> f32 {
        if self.is_logarithmic() {
            let value = value.clamp(self.min, self.max);
            return ((value / self.min).ln() / (self.max / self.min).ln()).clamp(0.0, 1.0);
        }
        let span = self.max - self.min;
        if span <= 0.0 {
            0.0
        } else {
            ((value - self.min) / span).clamp(0.0, 1.0)
        }
    }

    /// Valor del rango a partir de `[0, 1]` (sin sanear; según la curva).
    pub fn denormalize(&self, normalized: f32) -> f32 {
        let normalized = normalized.clamp(0.0, 1.0);
        if self.is_logarithmic() {
            return self.min * (self.max / self.min).powf(normalized);
        }
        self.min + normalized * (self.max - self.min)
    }
}

const fn spec(
    id: ParamId,
    name: &'static str,
    range: (f32, f32, f32),
    kind: ParamKind,
    unit: Unit,
) -> ParamSpec {
    ParamSpec {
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

#[allow(clippy::cast_precision_loss)]
const WAVEFORM_MAX: f32 = (Waveform::ALL.len() - 1) as f32;

const WAVEFORM: ParamSpec = spec(
    ParamId::Waveform,
    "WAVE",
    (0.0, WAVEFORM_MAX, 0.0),
    ParamKind::Choice,
    Unit::None,
);
const INVERT: ParamSpec = spec(
    ParamId::Invert,
    "INVERT",
    (0.0, 1.0, 0.0),
    ParamKind::Toggle,
    Unit::None,
);
const COARSE: ParamSpec = spec(
    ParamId::Coarse,
    "COARSE",
    (-24.0, 24.0, 0.0),
    ParamKind::Stepped,
    Unit::Semitones,
);
const FINE: ParamSpec = spec(
    ParamId::Fine,
    "FINE",
    (-100.0, 100.0, 0.0),
    ParamKind::Continuous,
    Unit::Cents,
);
const DETUNE: ParamSpec = spec(
    ParamId::Detune,
    "DETUNE",
    (-50.0, 50.0, 0.0),
    ParamKind::Continuous,
    Unit::Cents,
);
const PHASE_OFFSET: ParamSpec = spec(
    ParamId::PhaseOffset,
    "PHASE OFS",
    (0.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Percent,
);
const STEREO_PHASE: ParamSpec = spec(
    ParamId::StereoPhase,
    "ST PHASE",
    (0.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Percent,
);
const PHASE_RAND: ParamSpec = spec(
    ParamId::PhaseRand,
    "PHASE RAND",
    (0.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Percent,
);
const PAN: ParamSpec = spec(
    ParamId::Pan,
    "PAN",
    (-1.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Pan,
);
const VOLUME: ParamSpec = spec(
    ParamId::Volume,
    "VOLUME",
    (0.0, 1.0, 0.8),
    ParamKind::Continuous,
    Unit::Decibels,
);

const RELEASE: ParamSpec = ParamSpec {
    taper: Taper::Logarithmic,
    ..spec(
        ParamId::Release,
        "RELEASE",
        (DECLICK_RELEASE_MS, MAX_RELEASE_MS, DECLICK_RELEASE_MS),
        ParamKind::Continuous,
        Unit::Milliseconds,
    )
};

const ATTACK: ParamSpec = ParamSpec {
    taper: Taper::Logarithmic,
    ..spec(
        ParamId::Attack,
        "ATTACK",
        (DECLICK_ATTACK_MS, MAX_ATTACK_MS, DECLICK_ATTACK_MS),
        ParamKind::Continuous,
        Unit::Milliseconds,
    )
};

const DECAY: ParamSpec = ParamSpec {
    taper: Taper::Logarithmic,
    ..spec(
        ParamId::Decay,
        "DECAY",
        (MIN_DECAY_MS, MAX_DECAY_MS, DEFAULT_DECAY_MS),
        ParamKind::Continuous,
        Unit::Milliseconds,
    )
};
const SUSTAIN: ParamSpec = spec(
    ParamId::Sustain,
    "SUSTAIN",
    (0.0, 1.0, 1.0),
    ParamKind::Continuous,
    Unit::Percent,
);

/// Especificación continua con curva logarítmica.
const fn log_spec(
    id: ParamId,
    name: &'static str,
    range: (f32, f32, f32),
    unit: Unit,
) -> ParamSpec {
    ParamSpec {
        taper: Taper::Logarithmic,
        ..spec(id, name, range, ParamKind::Continuous, unit)
    }
}

#[allow(clippy::cast_precision_loss)]
const FILTER_TYPE_MAX: f32 = (FilterType::ALL.len() - 1) as f32;

const FILTER_TYPE: ParamSpec = spec(
    ParamId::FilterType,
    "FILTER",
    (0.0, FILTER_TYPE_MAX, 0.0),
    ParamKind::Choice,
    Unit::None,
);
const CUTOFF: ParamSpec = log_spec(
    ParamId::Cutoff,
    "CUTOFF",
    (MIN_CUTOFF_HZ, MAX_CUTOFF_HZ, MAX_CUTOFF_HZ),
    Unit::Hertz,
);
const RESONANCE: ParamSpec = spec(
    ParamId::Resonance,
    "RESO",
    (0.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Percent,
);
const FILTER_ENV_AMOUNT: ParamSpec = spec(
    ParamId::FilterEnvAmount,
    "ENV AMT",
    (-1.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Percent,
);
const KEY_TRACK: ParamSpec = spec(
    ParamId::KeyTrack,
    "KEY TRK",
    (0.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Percent,
);
const FILTER_ATTACK: ParamSpec = log_spec(
    ParamId::FilterAttack,
    "F ATTACK",
    (DECLICK_ATTACK_MS, MAX_ATTACK_MS, DECLICK_ATTACK_MS),
    Unit::Milliseconds,
);
const FILTER_DECAY: ParamSpec = log_spec(
    ParamId::FilterDecay,
    "F DECAY",
    (MIN_DECAY_MS, MAX_DECAY_MS, DEFAULT_DECAY_MS),
    Unit::Milliseconds,
);
const FILTER_SUSTAIN: ParamSpec = spec(
    ParamId::FilterSustain,
    "F SUSTAIN",
    (0.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Percent,
);
const FILTER_RELEASE: ParamSpec = log_spec(
    ParamId::FilterRelease,
    "F RELEASE",
    (
        DECLICK_RELEASE_MS,
        MAX_RELEASE_MS,
        DEFAULT_FILTER_RELEASE_MS,
    ),
    Unit::Milliseconds,
);

const VOICE_MODE: ParamSpec = spec(
    ParamId::VoiceMode,
    "POLY",
    (0.0, 1.0, 1.0),
    ParamKind::Toggle,
    Unit::None,
);

#[allow(clippy::cast_precision_loss)]
const LFO_WAVE_MAX: f32 = (LfoWave::ALL.len() - 1) as f32;

const LFO_WAVE: ParamSpec = spec(
    ParamId::LfoWave,
    "LFO WAVE",
    (0.0, LFO_WAVE_MAX, 0.0),
    ParamKind::Choice,
    Unit::None,
);
const LFO_RATE: ParamSpec = log_spec(
    ParamId::LfoRate,
    "LFO RATE",
    (MIN_LFO_RATE_HZ, MAX_LFO_RATE_HZ, DEFAULT_LFO_RATE_HZ),
    Unit::Hertz,
);
const LFO_PITCH: ParamSpec = spec(
    ParamId::LfoPitch,
    "VIBRATO",
    (0.0, MAX_LFO_PITCH_CENTS, 0.0),
    ParamKind::Continuous,
    Unit::Cents,
);
const LFO_AMP: ParamSpec = spec(
    ParamId::LfoAmp,
    "TREMOLO",
    (0.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Percent,
);
const LFO_FILTER: ParamSpec = spec(
    ParamId::LfoFilter,
    "LFO FILTER",
    (0.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Percent,
);

const DELAY_TIME: ParamSpec = log_spec(
    ParamId::DelayTime,
    "DELAY TIME",
    (MIN_DELAY_MS, MAX_DELAY_MS, DEFAULT_DELAY_MS),
    Unit::Milliseconds,
);
const DELAY_FEEDBACK: ParamSpec = spec(
    ParamId::DelayFeedback,
    "DELAY FB",
    (0.0, MAX_DELAY_FEEDBACK, 0.35),
    ParamKind::Continuous,
    Unit::Percent,
);
const DELAY_MIX: ParamSpec = spec(
    ParamId::DelayMix,
    "DELAY MIX",
    (0.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Percent,
);
const REVERB_SIZE: ParamSpec = spec(
    ParamId::ReverbSize,
    "REV SIZE",
    (0.0, 1.0, 0.5),
    ParamKind::Continuous,
    Unit::Percent,
);
const REVERB_DAMP: ParamSpec = spec(
    ParamId::ReverbDamp,
    "REV DAMP",
    (0.0, 1.0, 0.5),
    ParamKind::Continuous,
    Unit::Percent,
);
const REVERB_MIX: ParamSpec = spec(
    ParamId::ReverbMix,
    "REV MIX",
    (0.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Percent,
);

const SUB_LEVEL: ParamSpec = spec(
    ParamId::SubLevel,
    "SUB",
    (0.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Percent,
);
const PULSE_WIDTH: ParamSpec = spec(
    ParamId::PulseWidth,
    "PW",
    (MIN_PULSE_DUTY, 0.5, PULSE_DUTY_CYCLE),
    ParamKind::Continuous,
    Unit::Percent,
);
const LFO_PWM: ParamSpec = spec(
    ParamId::LfoPwm,
    "LFO PWM",
    (0.0, 1.0, 0.0),
    ParamKind::Continuous,
    Unit::Percent,
);

#[allow(clippy::cast_precision_loss)]
const CHORUS_MODE_MAX: f32 = (ChorusMode::ALL.len() - 1) as f32;

const CHORUS_MODE: ParamSpec = spec(
    ParamId::ChorusMode,
    "CHORUS",
    (0.0, CHORUS_MODE_MAX, 0.0),
    ParamKind::Choice,
    Unit::None,
);

const PLUCK_TONE: ParamSpec = spec(
    ParamId::PluckTone,
    "PLUCK TONE",
    (0.0, 1.0, DEFAULT_PLUCK_TONE),
    ParamKind::Continuous,
    Unit::Percent,
);

/// Parámetros de los efectos (spec 006).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectsParams {
    /// Tiempo del delay en ms (`MIN_DELAY_MS..=MAX_DELAY_MS`).
    pub delay_ms: f32,
    /// Realimentación del delay (`0..=MAX_DELAY_FEEDBACK`).
    pub delay_feedback: f32,
    /// Mezcla del delay 0..=1.
    pub delay_mix: f32,
    /// Tamaño de la reverb 0..=1.
    pub reverb_size: f32,
    /// Amortiguación de la reverb 0..=1.
    pub reverb_damp: f32,
    /// Mezcla de la reverb 0..=1.
    pub reverb_mix: f32,
    /// Modo del chorus (spec 012).
    pub chorus: ChorusMode,
}

/// Parámetros del LFO.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoParams {
    /// Forma.
    pub wave: LfoWave,
    /// Velocidad en Hz (`MIN_LFO_RATE_HZ..=MAX_LFO_RATE_HZ`).
    pub rate_hz: f32,
    /// Vibrato: desviación de pico en cents (`0..=MAX_LFO_PITCH_CENTS`).
    pub pitch_cents: f32,
    /// Trémolo 0..=1.
    pub amp_depth: f32,
    /// Profundidad sobre el corte 0..=1 (±`MAX_LFO_FILTER_OCTAVES`).
    pub filter_depth: f32,
    /// Profundidad sobre el ancho del pulso 0..=1 (±`MAX_PWM_SWING`).
    pub pwm_depth: f32,
}

/// Parámetros del filtro y de su envolvente.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterParams {
    /// Modo.
    pub filter_type: FilterType,
    /// Frecuencia de corte en Hz (`MIN_CUTOFF_HZ..=MAX_CUTOFF_HZ`).
    pub cutoff_hz: f32,
    /// Resonancia 0..=1.
    pub resonance: f32,
    /// Cantidad de envolvente −1..=1 (±`MAX_FILTER_ENV_OCTAVES`).
    pub env_amount: f32,
    /// Seguimiento de teclado 0..=1.
    pub key_track: f32,
    /// Ataque de la envolvente del filtro en ms.
    pub attack_ms: f32,
    /// Decay de la envolvente del filtro en ms.
    pub decay_ms: f32,
    /// Sustain de la envolvente del filtro 0..=1.
    pub sustain: f32,
    /// Release de la envolvente del filtro en ms.
    pub release_ms: f32,
}

impl Default for FilterParams {
    fn default() -> Self {
        OscillatorParams::default().filter
    }
}

/// Instantánea tipada de todos los parámetros del oscilador.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OscillatorParams {
    /// Forma de onda.
    pub waveform: Waveform,
    /// Polaridad invertida.
    pub invert: bool,
    /// Semitonos −24..=24.
    pub coarse_semitones: i8,
    /// Cents −100..=100.
    pub fine_cents: f32,
    /// Desafinación estéreo en cents −50..=50.
    pub detune_cents: f32,
    /// Desfase en ciclos 0..=1.
    pub phase_offset: f32,
    /// Desfase del canal derecho en ciclos 0..=1.
    pub stereo_phase: f32,
    /// Aleatoriedad de fase 0..=1.
    pub phase_rand: f32,
    /// Panorama −1..=1.
    pub pan: f32,
    /// Volumen lineal 0..=1.
    pub volume: f32,
    /// Nivel del sub-oscilador 0..=1 (spec 012).
    pub sub_level: f32,
    /// Ciclo de trabajo de la onda PULSE (`MIN_PULSE_DUTY..=0.5`).
    pub pulse_width: f32,
    /// Carácter de la cuerda pulsada 0..=1 (spec 021): solo actúa con la forma PLUCK.
    pub pluck_tone: f32,
    /// Release de la envolvente en ms (`DECLICK_RELEASE_MS..=MAX_RELEASE_MS`).
    pub release_ms: f32,
    /// Ataque de la envolvente en ms (`DECLICK_ATTACK_MS..=MAX_ATTACK_MS`).
    pub attack_ms: f32,
    /// Decay de la envolvente en ms (`MIN_DECAY_MS..=MAX_DECAY_MS`).
    pub decay_ms: f32,
    /// Nivel de sustain 0..=1.
    pub sustain: f32,
    /// Filtro y su envolvente.
    pub filter: FilterParams,
    /// Modo de voces.
    pub voice_mode: VoiceMode,
    /// LFO.
    pub lfo: LfoParams,
    /// Efectos.
    pub effects: EffectsParams,
}

impl Default for OscillatorParams {
    fn default() -> Self {
        Self::from_values(&ParamId::ALL.map(|id| id.spec().default))
    }
}

impl OscillatorParams {
    /// Construye la instantánea desde valores crudos indexados por [`ParamId::index`].
    /// Cada valor se sanea; un valor no finito toma el valor por defecto.
    pub fn from_values(values: &[f32; ParamId::COUNT]) -> Self {
        let get = |id: ParamId| -> f32 {
            let spec = id.spec();
            values
                .get(id.index())
                .and_then(|v| spec.sanitize(*v).ok())
                .unwrap_or(spec.default)
        };
        Self {
            waveform: Waveform::from_index(to_small_index(get(ParamId::Waveform)))
                .unwrap_or_default(),
            invert: get(ParamId::Invert) >= 0.5,
            coarse_semitones: to_semitones(get(ParamId::Coarse)),
            fine_cents: get(ParamId::Fine),
            detune_cents: get(ParamId::Detune),
            phase_offset: get(ParamId::PhaseOffset),
            stereo_phase: get(ParamId::StereoPhase),
            phase_rand: get(ParamId::PhaseRand),
            pan: get(ParamId::Pan),
            volume: get(ParamId::Volume),
            sub_level: get(ParamId::SubLevel),
            pulse_width: get(ParamId::PulseWidth),
            pluck_tone: get(ParamId::PluckTone),
            release_ms: get(ParamId::Release),
            attack_ms: get(ParamId::Attack),
            decay_ms: get(ParamId::Decay),
            sustain: get(ParamId::Sustain),
            filter: FilterParams {
                filter_type: FilterType::from_index(to_small_index(get(ParamId::FilterType)))
                    .unwrap_or_default(),
                cutoff_hz: get(ParamId::Cutoff),
                resonance: get(ParamId::Resonance),
                env_amount: get(ParamId::FilterEnvAmount),
                key_track: get(ParamId::KeyTrack),
                attack_ms: get(ParamId::FilterAttack),
                decay_ms: get(ParamId::FilterDecay),
                sustain: get(ParamId::FilterSustain),
                release_ms: get(ParamId::FilterRelease),
            },
            voice_mode: if get(ParamId::VoiceMode) >= 0.5 {
                VoiceMode::Poly
            } else {
                VoiceMode::Mono
            },
            lfo: LfoParams {
                wave: LfoWave::from_index(to_small_index(get(ParamId::LfoWave)))
                    .unwrap_or_default(),
                rate_hz: get(ParamId::LfoRate),
                pitch_cents: get(ParamId::LfoPitch),
                amp_depth: get(ParamId::LfoAmp),
                filter_depth: get(ParamId::LfoFilter),
                pwm_depth: get(ParamId::LfoPwm),
            },
            effects: effects_from(&get),
        }
    }
}

/// Parámetros de efectos a partir del lector de valores saneados de `from_values`.
fn effects_from(get: &impl Fn(ParamId) -> f32) -> EffectsParams {
    EffectsParams {
        delay_ms: get(ParamId::DelayTime),
        delay_feedback: get(ParamId::DelayFeedback),
        delay_mix: get(ParamId::DelayMix),
        reverb_size: get(ParamId::ReverbSize),
        reverb_damp: get(ParamId::ReverbDamp),
        reverb_mix: get(ParamId::ReverbMix),
        chorus: ChorusMode::from_index(to_small_index(get(ParamId::ChorusMode)))
            .unwrap_or_default(),
    }
}

/// Convierte un valor ya saneado y redondeado (0..=5) a índice.
pub(crate) fn to_small_index(value: f32) -> u8 {
    // Saneado previamente a un entero pequeño no negativo.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = value.round().clamp(0.0, f32::from(u8::MAX)) as u8;
    index
}

/// Convierte un valor ya saneado (−24..=24) a semitonos enteros.
pub(crate) fn to_semitones(value: f32) -> i8 {
    #[allow(clippy::cast_possible_truncation)]
    let semis = value.round().clamp(f32::from(i8::MIN), f32::from(i8::MAX)) as i8;
    semis
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_dense_and_ordered() {
        for (i, id) in ParamId::ALL.iter().enumerate() {
            assert_eq!(id.index(), i);
            assert_eq!(id.spec().id, *id);
        }
    }

    #[test]
    fn defaults_are_inside_their_ranges() {
        for id in ParamId::ALL {
            let s = id.spec();
            assert!(s.min <= s.default && s.default <= s.max, "{id:?}");
        }
    }

    #[test]
    fn sanitize_rejects_non_finite() {
        assert_eq!(
            ParamId::Fine.spec().sanitize(f32::NAN),
            Err(ParamError::NotFinite)
        );
        assert_eq!(
            ParamId::Fine.spec().sanitize(f32::INFINITY),
            Err(ParamError::NotFinite)
        );
    }

    #[test]
    fn sanitize_clamps_and_rounds() {
        assert_eq!(ParamId::Coarse.spec().sanitize(99.0), Ok(24.0));
        assert_eq!(ParamId::Coarse.spec().sanitize(3.4), Ok(3.0));
        assert_eq!(ParamId::Fine.spec().sanitize(-150.0), Ok(-100.0));
        assert_eq!(ParamId::Fine.spec().sanitize(12.5), Ok(12.5));
        assert_eq!(ParamId::Waveform.spec().sanitize(9.0), Ok(7.0));
    }

    #[test]
    fn normalize_roundtrip() {
        let s = ParamId::Coarse.spec();
        assert!((s.normalize(0.0) - 0.5).abs() < 1e-6);
        assert!((s.denormalize(0.75) - 12.0).abs() < 1e-5);
        assert_eq!(s.normalize(100.0), 1.0);
    }

    #[test]
    fn default_params_match_spec() {
        let p = OscillatorParams::default();
        assert_eq!(p.waveform, Waveform::Sine);
        assert!(!p.invert);
        assert_eq!(p.coarse_semitones, 0);
        assert!((p.volume - 0.8).abs() < 1e-6);
    }

    #[test]
    fn from_values_maps_types() {
        let mut v = ParamId::ALL.map(|id| id.spec().default);
        v[ParamId::Waveform.index()] = 4.0;
        v[ParamId::Invert.index()] = 1.0;
        v[ParamId::Coarse.index()] = -12.0;
        v[ParamId::Volume.index()] = f32::NAN;
        let p = OscillatorParams::from_values(&v);
        assert_eq!(p.waveform, Waveform::Saw);
        assert!(p.invert);
        assert_eq!(p.coarse_semitones, -12);
        assert!(
            (p.volume - 0.8).abs() < 1e-6,
            "NaN cae al valor por defecto"
        );
    }

    #[test]
    fn release_is_logarithmic_and_defaults_to_declick() {
        let s = ParamId::Release.spec();
        assert!((s.default - DECLICK_RELEASE_MS).abs() < 1e-6);
        assert!((s.denormalize(0.0) - DECLICK_RELEASE_MS).abs() < 1e-3);
        assert!((s.denormalize(1.0) - MAX_RELEASE_MS).abs() < 1e-1);
        // Mitad del recorrido = media geométrica (≈ 387 ms), no la aritmética.
        let mid = s.denormalize(0.5);
        assert!((mid - (DECLICK_RELEASE_MS * MAX_RELEASE_MS).sqrt()).abs() < 1.0);
        for x in [0.0, 0.1, 0.33, 0.5, 0.9, 1.0] {
            assert!((s.normalize(s.denormalize(x)) - x).abs() < 1e-4, "{x}");
        }
        assert_eq!(s.normalize(0.0), 0.0);
        assert_eq!(s.normalize(1e9), 1.0);
        assert!((OscillatorParams::default().release_ms - DECLICK_RELEASE_MS).abs() < 1e-6);
    }

    #[test]
    fn attack_is_logarithmic_and_defaults_to_declick() {
        let s = ParamId::Attack.spec();
        assert!((s.default - DECLICK_ATTACK_MS).abs() < 1e-6);
        assert!((s.denormalize(0.0) - DECLICK_ATTACK_MS).abs() < 1e-3);
        assert!((s.denormalize(1.0) - MAX_ATTACK_MS).abs() < 1e-1);
        assert!((OscillatorParams::default().attack_ms - DECLICK_ATTACK_MS).abs() < 1e-6);
    }

    #[test]
    fn decay_and_sustain_defaults_keep_the_original_sound() {
        let p = OscillatorParams::default();
        assert!((p.sustain - 1.0).abs() < 1e-6);
        assert!((p.decay_ms - DEFAULT_DECAY_MS).abs() < 1e-6);
        assert_eq!(ParamId::Decay.spec().taper, Taper::Logarithmic);
        assert_eq!(ParamId::Sustain.spec().taper, Taper::Linear);
    }

    #[test]
    fn filter_defaults_are_transparent() {
        let f = OscillatorParams::default().filter;
        assert_eq!(f.filter_type, FilterType::LowPass);
        assert!((f.cutoff_hz - MAX_CUTOFF_HZ).abs() < 1e-3);
        assert_eq!(f.resonance, 0.0);
        assert_eq!(f.env_amount, 0.0);
        assert_eq!(f.key_track, 0.0);
        assert_eq!(FilterParams::default(), f);
    }

    #[test]
    fn cutoff_is_logarithmic() {
        let s = ParamId::Cutoff.spec();
        assert_eq!(s.taper, Taper::Logarithmic);
        // Mitad del recorrido = media geométrica 20 Hz · 20 kHz ≈ 632 Hz.
        assert!((s.denormalize(0.5) - 632.46).abs() < 1.0);
        assert_eq!(s.sanitize(5.0), Ok(MIN_CUTOFF_HZ));
    }

    #[test]
    fn filter_values_are_mapped() {
        let mut v = ParamId::ALL.map(|id| id.spec().default);
        v[ParamId::FilterType.index()] = 2.0;
        v[ParamId::Cutoff.index()] = 800.0;
        v[ParamId::FilterEnvAmount.index()] = -3.0;
        v[ParamId::FilterSustain.index()] = 0.4;
        let f = OscillatorParams::from_values(&v).filter;
        assert_eq!(f.filter_type, FilterType::HighPass);
        assert!((f.cutoff_hz - 800.0).abs() < 1e-3);
        assert_eq!(f.env_amount, -1.0, "saturado al rango");
        assert!((f.sustain - 0.4).abs() < 1e-6);
    }

    #[test]
    fn keys_are_unique_snake_case_and_roundtrip() {
        for id in ParamId::ALL {
            let key = id.key();
            assert!(
                !key.is_empty() && key.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                "{key}"
            );
            assert_eq!(ParamId::from_key(key), Some(id));
        }
        assert_eq!(ParamId::from_key("nope"), None);
    }

    #[test]
    fn param_names_are_unique() {
        // La GUI usa el nombre como id de widget.
        for a in ParamId::ALL {
            for b in ParamId::ALL {
                if a != b {
                    assert_ne!(a.spec().name, b.spec().name);
                }
            }
        }
    }

    #[test]
    fn voice_mode_defaults_to_poly() {
        assert_eq!(OscillatorParams::default().voice_mode, VoiceMode::Poly);
        let mut v = ParamId::ALL.map(|id| id.spec().default);
        v[ParamId::VoiceMode.index()] = 0.0;
        assert_eq!(
            OscillatorParams::from_values(&v).voice_mode,
            VoiceMode::Mono
        );
        assert_eq!(VoiceMode::Mono.label(), "MONO");
    }

    #[test]
    fn lfo_defaults_do_nothing() {
        let l = OscillatorParams::default().lfo;
        assert_eq!(l.wave, LfoWave::Sine);
        assert!((l.rate_hz - DEFAULT_LFO_RATE_HZ).abs() < 1e-6);
        assert_eq!(
            (l.pitch_cents, l.amp_depth, l.filter_depth),
            (0.0, 0.0, 0.0)
        );
        assert_eq!(ParamId::LfoRate.spec().taper, Taper::Logarithmic);
        for w in LfoWave::ALL {
            assert_eq!(LfoWave::from_index(w.index()), Some(w));
        }
        assert_eq!(LfoWave::from_index(5), None);
    }

    #[test]
    fn filter_type_index_roundtrip() {
        for t in FilterType::ALL {
            assert_eq!(FilterType::from_index(t.index()), Some(t));
        }
        assert_eq!(FilterType::from_index(3), None);
    }

    #[test]
    fn juno_params_default_to_the_previous_sound() {
        let p = OscillatorParams::default();
        assert_eq!(p.sub_level, 0.0);
        assert!((p.pulse_width - PULSE_DUTY_CYCLE).abs() < 1e-6);
        assert_eq!(p.lfo.pwm_depth, 0.0);
        assert_eq!(p.effects.chorus, ChorusMode::Off);
        assert_eq!(
            ParamId::ALL[ParamId::ChorusMode.index() + 1],
            ParamId::PluckTone
        );
        for m in ChorusMode::ALL {
            assert_eq!(ChorusMode::from_index(m.index()), Some(m));
        }
        let mut v = ParamId::ALL.map(|id| id.spec().default);
        v[ParamId::ChorusMode.index()] = 2.0;
        v[ParamId::PulseWidth.index()] = 0.9;
        let p = OscillatorParams::from_values(&v);
        assert_eq!(p.effects.chorus, ChorusMode::Two);
        assert!((p.pulse_width - 0.5).abs() < 1e-6, "saturado al rango");
    }

    #[test]
    fn waveform_index_roundtrip() {
        for w in Waveform::ALL {
            assert_eq!(Waveform::from_index(w.index()), Some(w));
            assert_ne!(w.label(), "");
        }
        assert_eq!(Waveform::from_index(8), None);
    }

    #[test]
    fn pluck_is_appended_and_tone_defaults_to_half() {
        assert_eq!(Waveform::Pluck.index(), 7);
        assert_eq!(Waveform::Pluck.label(), "Pluck");
        assert_eq!(
            ParamId::ALL.last(),
            Some(&ParamId::PluckTone),
            "nuevos al final"
        );
        assert_eq!(ParamId::from_key("pluck_tone"), Some(ParamId::PluckTone));
        let p = OscillatorParams::default();
        assert!((p.pluck_tone - DEFAULT_PLUCK_TONE).abs() < 1e-6);
        let mut v = ParamId::ALL.map(|id| id.spec().default);
        v[ParamId::PluckTone.index()] = 3.0;
        v[ParamId::Waveform.index()] = 7.0;
        let p = OscillatorParams::from_values(&v);
        assert_eq!(p.waveform, Waveform::Pluck);
        assert!((p.pluck_tone - 1.0).abs() < 1e-6, "saturado al rango");
    }
}
