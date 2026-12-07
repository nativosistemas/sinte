//! Voces de percusión sintetizadas (spec 009, research R7).
//!
//! Cada pista tiene una sola voz ([`DrumVoice`]): sin `Box` ni `dyn`, todo en el array fijo del
//! motor. Re-disparar o cortar (choke) una voz que suena no la corta en seco: la voz vieja se
//! funde en `DRUM_DECLICK_MS` mientras la nueva empieza en su frame exacto.

mod clap;
mod hat;
mod kick;
mod rim;
mod snare;
mod tom;

pub use clap::Clap;
pub use hat::Hat;
pub use kick::Kick;
pub use rim::Rim;
pub use snare::Snare;
pub use tom::Tom;

use super::params::{DrumParamId, DrumParams};
use super::track::Track;
use crate::constants::{DRUM_DECLICK_MS, MAX_CUTOFF_RATIO};
use crate::filter::{SvfCoefficients, svf_gain};
use crate::frame::SampleRate;
use crate::noise::Noise;
use crate::phase::{Phase, increment_for};

/// Nivel de envolvente por debajo del cual una voz se considera en silencio (−80 dB).
pub const SILENCE_LEVEL: f32 = 1e-4;
/// Caída de −60 dB expresada como factor de amplitud.
const MINUS_60_DB: f32 = 1e-3;

/// Lo que una voz necesita saber al dispararse (leído de la instantánea de parámetros).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Ganancia del golpe (velocidad y acento, sin LEVEL).
    pub gain: f32,
    /// TUNE de la pista (Hz o semitonos según la pista; 0 si no tiene).
    pub tune: f32,
    /// DECAY de la pista, en ms.
    pub decay_ms: f32,
    /// Tercer control (PUNCH, SNAPPY, TONE o SPREAD según la pista; 0 si no tiene).
    pub shape: f32,
    /// Cuarto control (DRIVE o TONE de la SNARE; 0 si no tiene).
    pub extra: f32,
}

impl Hit {
    /// Parámetros de sonido de `track` en la instantánea `params`, con ganancia `gain`.
    pub fn for_track(track: Track, params: &DrumParams, gain: f32) -> Self {
        let sound = DrumParamId::sound(track);
        let value = |id: DrumParamId| params.get(id);
        let by_name = |name: &str| {
            sound
                .iter()
                .find(|id| id.spec().name == name)
                .map_or(0.0, |id| value(*id))
        };
        let (shape, extra) = match track {
            Track::Kick => (by_name("PUNCH"), by_name("DRIVE")),
            Track::Snare => (by_name("SNAPPY"), by_name("TONE")),
            Track::Clap => (by_name("TONE"), by_name("SPREAD")),
            Track::ClosedHat | Track::OpenHat | Track::Rim => (by_name("TONE"), 0.0),
            Track::LowTom | Track::HighTom => (0.0, 0.0),
        };
        Self {
            gain,
            tune: by_name("TUNE"),
            decay_ms: by_name("DECAY"),
            shape,
            extra,
        }
    }
}

/// Envolvente exponencial: `level` multiplicado por `coef` en cada muestra.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ExpDecay {
    level: f32,
    coef: f32,
}

impl ExpDecay {
    /// Envolvente que empieza en `start` y cae 60 dB en `ms` milisegundos.
    pub fn new(start: f32, ms: f32, sample_rate: SampleRate) -> Self {
        Self {
            level: start,
            coef: decay_coefficient(ms, sample_rate),
        }
    }

    /// Nivel actual y avance una muestra.
    pub fn next_sample(&mut self) -> f32 {
        let level = self.level;
        self.level *= self.coef;
        level
    }

    /// Nivel actual.
    pub const fn level(&self) -> f32 {
        self.level
    }

    /// `true` cuando ha caído por debajo de [`SILENCE_LEVEL`].
    pub fn is_silent(&self) -> bool {
        self.level < SILENCE_LEVEL
    }
}

/// Factor por muestra que hace caer la amplitud 60 dB en `ms` milisegundos (se calcula al
/// disparar, nunca por muestra).
pub fn decay_coefficient(ms: f32, sample_rate: SampleRate) -> f32 {
    let samples = sample_rate.samples_for_ms(ms.max(0.1));
    // `samples ≥ 1`: la raíz enésima de −60 dB está en (0, 1).
    #[allow(clippy::cast_precision_loss)]
    let samples = samples as f32;
    MINUS_60_DB.powf(1.0 / samples)
}

/// Oscilador senoidal con fase Q0.32.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sine {
    phase: Phase,
}

/// Seno de una fase en `[0, 1)` por aproximación parabólica con un paso de corrección
/// (error máximo ≈ 0,001): unas 4 veces más barata que `sin` y sin diferencia audible en
/// percusión. Empieza en 0 en la fase 0, como el seno.
pub fn fast_sin(unit: f32) -> f32 {
    // Fase a [-1, 1): x = 2·unit − 1 recorre medio ciclo negativo y medio positivo.
    let x = if unit < 0.5 {
        2.0 * unit
    } else {
        2.0 * unit - 2.0
    };
    let y = 4.0 * x * (1.0 - x.abs());
    0.225_f32.mul_add(y * y.abs() - y, y)
}

/// Incremento Q0.32 de `hz` a `sample_rate` (se llama al disparar, no por muestra, salvo en
/// los barridos de tono).
pub fn increment(hz: f32, sample_rate: SampleRate) -> u32 {
    increment_for(f64::from(hz), sample_rate.as_f64())
}

impl Sine {
    /// Muestra a `hz` y avance una muestra. Empieza en fase 0 (sin clic al disparar).
    pub fn next(&mut self, hz: f32, sample_rate: SampleRate) -> f32 {
        self.next_with(increment(hz, sample_rate))
    }

    /// Muestra con un incremento ya calculado y avance una muestra.
    pub fn next_with(&mut self, increment: u32) -> f32 {
        let out = fast_sin(self.phase.to_unit());
        self.phase = self.phase.advanced(increment);
        out
    }

    /// Fase Q0.32 actual (para osciladores cuadrados).
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    /// Avanza la fase sin calcular el seno.
    pub fn advance(&mut self, increment: u32) {
        self.phase = self.phase.advanced(increment);
    }
}

/// Coeficientes de SVF para `cutoff_hz`, saturado por debajo de Nyquist.
pub fn svf_coefficients(cutoff_hz: f32, q: f32, sample_rate: SampleRate) -> SvfCoefficients {
    let max = MAX_CUTOFF_RATIO * sample_rate.as_f64();
    let cutoff = f64::from(cutoff_hz).clamp(20.0, max);
    SvfCoefficients::new(svf_gain(cutoff, sample_rate), q)
}

/// Comportamiento común de las voces.
pub trait Voice: Copy + std::fmt::Debug {
    /// Voz en silencio.
    fn silent() -> Self;
    /// Empieza un golpe desde cero.
    fn trigger(&mut self, hit: &Hit, sample_rate: SampleRate);
    /// Muestra siguiente (RT).
    fn next(&mut self, noise: &mut Noise, sample_rate: SampleRate) -> f32;
    /// `true` cuando ya no suena.
    fn is_idle(&self) -> bool;
}

/// Una voz con su fundido de declick: la voz `fading` es la anterior, que cae a 0 en
/// `DRUM_DECLICK_MS` mientras `current` empieza.
#[derive(Debug, Clone, Copy)]
pub struct Slot<V: Voice> {
    current: V,
    fading: V,
    /// Muestras que le quedan al fundido.
    fade_left: u32,
    /// Duración del fundido, en muestras (≥ 1).
    fade_total: u32,
}

impl<V: Voice> Slot<V> {
    fn new(sample_rate: SampleRate) -> Self {
        Self {
            current: V::silent(),
            fading: V::silent(),
            fade_left: 0,
            fade_total: sample_rate.samples_for_ms(DRUM_DECLICK_MS).max(1),
        }
    }

    fn fade_out_current(&mut self) {
        if !self.current.is_idle() {
            self.fading = self.current;
            self.fade_left = self.fade_total;
        }
        self.current = V::silent();
    }

    fn trigger(&mut self, hit: &Hit, sample_rate: SampleRate) {
        self.fade_out_current();
        self.current.trigger(hit, sample_rate);
    }

    fn next(&mut self, noise: &mut Noise, sample_rate: SampleRate) -> f32 {
        let mut out = if self.current.is_idle() {
            0.0
        } else {
            self.current.next(noise, sample_rate)
        };
        if self.fade_left > 0 {
            // Rampa lineal de 1 a 1/fade_total; cociente de enteros pequeños (≤ 2²⁴).
            #[allow(clippy::cast_precision_loss)]
            let gain = self.fade_left as f32 / self.fade_total as f32;
            out += self.fading.next(noise, sample_rate) * gain;
            self.fade_left -= 1;
        }
        out
    }

    fn is_idle(&self) -> bool {
        self.current.is_idle() && self.fade_left == 0
    }
}

/// Voz de una pista (despacho estático, sin reservas).
#[derive(Debug, Clone, Copy)]
pub enum VoiceKind {
    /// KICK.
    Kick(Slot<Kick>),
    /// SNARE.
    Snare(Slot<Snare>),
    /// CLAP.
    Clap(Slot<Clap>),
    /// Hats (cerrado y abierto).
    Hat(Slot<Hat>),
    /// Toms (grave y agudo).
    Tom(Slot<Tom>),
    /// RIM SHOT.
    Rim(Slot<Rim>),
}

/// La voz de una pista con su propio generador de ruido (determinista por pista).
#[derive(Debug, Clone)]
pub struct DrumVoice {
    kind: VoiceKind,
    noise: Noise,
    sample_rate: SampleRate,
}

macro_rules! each_slot {
    ($kind:expr, $slot:ident => $body:expr) => {
        match $kind {
            VoiceKind::Kick($slot) => $body,
            VoiceKind::Snare($slot) => $body,
            VoiceKind::Clap($slot) => $body,
            VoiceKind::Hat($slot) => $body,
            VoiceKind::Tom($slot) => $body,
            VoiceKind::Rim($slot) => $body,
        }
    };
}

impl DrumVoice {
    /// Voz de `track` a `sample_rate`; el ruido usa la semilla `seed ^ índice de pista`.
    pub fn new(track: Track, sample_rate: SampleRate, seed: u64) -> Self {
        let kind = match track {
            Track::Kick => VoiceKind::Kick(Slot::new(sample_rate)),
            Track::Snare => VoiceKind::Snare(Slot::new(sample_rate)),
            Track::Clap => VoiceKind::Clap(Slot::new(sample_rate)),
            Track::ClosedHat | Track::OpenHat => VoiceKind::Hat(Slot::new(sample_rate)),
            Track::LowTom | Track::HighTom => VoiceKind::Tom(Slot::new(sample_rate)),
            Track::Rim => VoiceKind::Rim(Slot::new(sample_rate)),
        };
        let index = u64::try_from(track.index()).unwrap_or(0);
        Self {
            kind,
            noise: Noise::new(seed ^ (index + 1)),
            sample_rate,
        }
    }

    /// Dispara un golpe (RT).
    pub fn trigger(&mut self, hit: &Hit) {
        let sample_rate = self.sample_rate;
        each_slot!(&mut self.kind, slot => slot.trigger(hit, sample_rate));
    }

    /// Corta la voz con el fundido de declick (choke, RT).
    pub fn choke(&mut self) {
        each_slot!(&mut self.kind, slot => slot.fade_out_current());
    }

    /// Muestra siguiente (RT).
    pub fn next_sample(&mut self) -> f32 {
        let (noise, sample_rate) = (&mut self.noise, self.sample_rate);
        each_slot!(&mut self.kind, slot => slot.next(noise, sample_rate))
    }

    /// `true` cuando ya no suena.
    pub fn is_idle(&self) -> bool {
        each_slot!(&self.kind, slot => slot.is_idle())
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    pub fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap_or_else(|_| unreachable!())
    }

    /// Golpe con los valores por defecto de la pista.
    pub fn default_hit(track: Track) -> Hit {
        Hit::for_track(track, &DrumParams::default(), 1.0)
    }

    /// Renderiza `frames` muestras de una voz recién disparada.
    pub fn render(track: Track, hit: &Hit, frames: usize) -> Vec<f32> {
        let mut voice = DrumVoice::new(track, sr(), 1);
        voice.trigger(hit);
        (0..frames).map(|_| voice.next_sample()).collect()
    }

    /// Último frame cuyo valor absoluto supera `threshold` (+1), o 0.
    pub fn audible_len(samples: &[f32], threshold: f32) -> usize {
        samples
            .iter()
            .rposition(|x| x.abs() > threshold)
            .map_or(0, |i| i + 1)
    }

    /// Mayor salto entre muestras consecutivas.
    pub fn max_jump(samples: &[f32]) -> f32 {
        samples
            .windows(2)
            .map(|w| match w {
                [a, b] => (b - a).abs(),
                _ => 0.0,
            })
            .fold(0.0, f32::max)
    }

    /// Comprobaciones comunes de T016 para una pista.
    pub fn check_voice(track: Track) {
        let hit = default_hit(track);
        let frames = 96_000;
        let out = render(track, &hit, frames);
        assert!(
            out.iter().all(|x| x.is_finite() && x.abs() <= 1.5),
            "{track:?} acotada"
        );
        assert!(out.iter().any(|x| x.abs() > 0.01), "{track:?} suena");
        let limit_ms = hit.decay_ms * 10.0;
        let limit = usize::try_from(sr().samples_for_ms(limit_ms)).unwrap_or(usize::MAX);
        assert!(
            audible_len(&out, SILENCE_LEVEL) <= limit.min(frames),
            "{track:?} cae a silencio antes de DECAY·10"
        );
        let mut voice = DrumVoice::new(track, sr(), 1);
        voice.trigger(&hit);
        for _ in 0..200 {
            voice.next_sample();
        }
        assert!(!voice.is_idle());
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    #[test]
    fn every_voice_sounds_and_decays() {
        for track in Track::ALL {
            check_voice(track);
        }
    }

    #[test]
    fn retrigger_crossfades_without_a_click() {
        for track in [Track::Kick, Track::LowTom, Track::Snare] {
            let hit = default_hit(track);
            let mut voice = DrumVoice::new(track, sr(), 1);
            voice.trigger(&hit);
            let mut out: Vec<f32> = (0..1_000).map(|_| voice.next_sample()).collect();
            let before = max_jump(&out);
            voice.trigger(&hit);
            out.extend((0..1_000).map(|_| voice.next_sample()));
            let jump = max_jump(out.get(990..1_010).unwrap_or_default());
            assert!(
                jump <= before * 1.5 + 0.05,
                "{track:?}: salto {jump} frente a {before}"
            );
        }
    }

    #[test]
    fn choke_fades_out_in_declick_time() {
        let hit = default_hit(Track::OpenHat);
        let mut voice = DrumVoice::new(Track::OpenHat, sr(), 1);
        voice.trigger(&hit);
        for _ in 0..2_000 {
            voice.next_sample();
        }
        voice.choke();
        let declick = usize::try_from(sr().samples_for_ms(DRUM_DECLICK_MS)).unwrap_or(0);
        for _ in 0..declick {
            voice.next_sample();
        }
        assert!(voice.is_idle());
        assert!(voice.next_sample().abs() < f32::EPSILON);
    }

    #[test]
    fn decay_coefficient_reaches_minus_60_db() {
        let mut env = ExpDecay::new(1.0, 100.0, sr());
        for _ in 0..4_800 {
            env.next_sample();
        }
        assert!((env.level() - 1e-3).abs() < 1e-4, "nivel {}", env.level());
    }

    #[test]
    fn hit_reads_the_track_controls() {
        let mut p = DrumParams::default();
        p.set(DrumParamId::KickPunch, 0.9);
        p.set(DrumParamId::SnareTone, 0.2);
        let kick = Hit::for_track(Track::Kick, &p, 0.5);
        assert!((kick.shape - 0.9).abs() < 1e-6 && (kick.gain - 0.5).abs() < 1e-6);
        assert!((kick.tune - 50.0).abs() < 1e-6 && (kick.decay_ms - 400.0).abs() < 1e-6);
        let snare = Hit::for_track(Track::Snare, &p, 1.0);
        assert!((snare.extra - 0.2).abs() < 1e-6);
        let tom = Hit::for_track(Track::LowTom, &p, 1.0);
        assert!(tom.shape.abs() < f32::EPSILON);
    }

    #[test]
    fn fast_sine_tracks_the_real_sine() {
        for i in 0..1_000 {
            #[allow(clippy::cast_precision_loss)]
            let unit = i as f32 / 1_000.0;
            let exact = (unit * std::f32::consts::TAU).sin();
            assert!((fast_sin(unit) - exact).abs() < 2e-3, "fase {unit}");
        }
        assert!(fast_sin(0.0).abs() < f32::EPSILON);
    }
}
