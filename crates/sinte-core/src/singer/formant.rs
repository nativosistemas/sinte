//! Motor de formantes (research R4): fuente KLGLOTT88 → cascada de 5 `Svf` (rama sonora) más una
//! rama paralela de ruido para la fricación y las explosiones.
//!
//! RT-safe: todo se reserva en `new`; `render` no reserva, no toma locks y no tiene caminos de
//! panic.

use super::backend::{VoiceBackend, VoiceFrame};
use super::glottal::{GlottalSource, open_quotient};
use super::phones::{FormantTarget, formant_target};
use crate::constants::{FORMANT_COUNT, MAX_CUTOFF_RATIO, MIN_CUTOFF_HZ, SINGER_NOISE_SEED};
use crate::filter::{Svf, SvfCoefficients, svf_gain};
use crate::frame::SampleRate;
use crate::noise::Noise;

/// Ganancia de la rama sonora (calibrada para que una vocal sostenida ronde −10 dBFS RMS).
const VOICED_GAIN: f32 = 0.5;
/// Ganancia del aire dentro de la rama sonora.
const ASPIRATION_GAIN: f32 = 0.25;
/// Ganancia de la rama de fricación (con los pasabanda de 4.º orden).
const FRICATION_GAIN: f32 = 0.95;
/// Semilla del ruido de la fricación respecto de la del aire.
const FRICATION_SEED_OFFSET: u64 = 0x0F21_CA71;

/// Interpola dos objetivos (`blend` = 0 → `a`, 1 → `b`).
fn mix(a: &FormantTarget, b: &FormantTarget, blend: f32) -> FormantTarget {
    let t = if blend.is_finite() {
        blend.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    let mut out = *b;
    for (o, (x, y)) in out
        .formants
        .iter_mut()
        .zip(a.formants.iter().zip(&b.formants))
    {
        *o = lerp(*x, *y);
    }
    for (o, (x, y)) in out
        .bandwidths
        .iter_mut()
        .zip(a.bandwidths.iter().zip(&b.bandwidths))
    {
        *o = lerp(*x, *y);
    }
    for (o, (x, y)) in out.fric_hz.iter_mut().zip(a.fric_hz.iter().zip(&b.fric_hz)) {
        *o = lerp(*x, *y);
    }
    for (o, (x, y)) in out.fric_bw.iter_mut().zip(a.fric_bw.iter().zip(&b.fric_bw)) {
        *o = lerp(*x, *y);
    }
    out.voicing = lerp(a.voicing, b.voicing);
    out.frication = lerp(a.frication, b.frication);
    out.fric_hp = lerp(a.fric_hp, b.fric_hp);
    out.zero_hz = lerp(a.zero_hz, b.zero_hz);
    out.zero_bw = lerp(a.zero_bw, b.zero_bw);
    out.zero_depth = lerp(a.zero_depth, b.zero_depth);
    out
}

/// Objetivo del bloque: formantes y forma del ruido de `formants`, niveles de `levels`.
fn shape(formants: &FormantTarget, levels: &FormantTarget) -> FormantTarget {
    FormantTarget {
        voicing: levels.voicing,
        frication: levels.frication,
        fric_hp: levels.fric_hp,
        ..*formants
    }
}

/// Motor de formantes.
#[derive(Debug, Clone)]
pub struct FormantBackend {
    sample_rate: SampleRate,
    source: GlottalSource,
    noise: Noise,
    cascade: [Svf; FORMANT_COUNT],
    cascade_coefficients: [SvfCoefficients; FORMANT_COUNT],
    /// Dos resonancias del ruido, cada una de dos etapas (pasabanda de 4.º orden: la explosión de
    /// /p/ o /k/ no deja pasar el ruido agudo que la confundiría con /t/).
    frication: [[Svf; 2]; 2],
    frication_coefficients: [SvfCoefficients; 2],
    /// Antiformante de las nasales y de /l/ (muesca después de la cascada).
    antiformant: Svf,
    antiformant_coefficients: SvfCoefficients,
    zero_depth: f32,
    voicing: f32,
    noise_level: f32,
    noise_hp: f32,
    breath: f32,
}

impl FormantBackend {
    /// Coeficientes de un resonador en `hz` con ancho de banda `bw`.
    fn coefficients(&self, hz: f32, bw: f32, scale: f32) -> SvfCoefficients {
        let max = MAX_CUTOFF_RATIO * self.sample_rate.as_f64();
        let hz = f64::from(hz * scale).clamp(f64::from(MIN_CUTOFF_HZ), max);
        let hz_f32 = f32_of(hz);
        SvfCoefficients::new(svf_gain(hz, self.sample_rate), hz_f32 / bw.max(1.0))
    }
}

/// `f64` ya acotado a un rango de frecuencias audibles a `f32`.
fn f32_of(hz: f64) -> f32 {
    // `hz` ∈ [MIN_CUTOFF_HZ, 0,45·fs]: cabe en f32.
    #[allow(clippy::cast_possible_truncation)]
    let hz = hz as f32;
    hz
}

impl VoiceBackend for FormantBackend {
    fn new(sample_rate: SampleRate) -> Self {
        let neutral = SvfCoefficients::new(0.1, 1.0);
        let mut backend = Self {
            sample_rate,
            source: GlottalSource::new(sample_rate, SINGER_NOISE_SEED),
            noise: Noise::new(SINGER_NOISE_SEED ^ FRICATION_SEED_OFFSET),
            cascade: [Svf::default(); FORMANT_COUNT],
            cascade_coefficients: [neutral; FORMANT_COUNT],
            frication: [[Svf::default(); 2]; 2],
            frication_coefficients: [neutral; 2],
            antiformant: Svf::default(),
            antiformant_coefficients: neutral,
            zero_depth: 0.0,
            voicing: 0.0,
            noise_level: 0.0,
            noise_hp: 0.0,
            breath: 0.0,
        };
        backend.reset(SINGER_NOISE_SEED);
        backend
    }

    fn reset(&mut self, seed: u64) {
        self.source.reset(seed);
        self.noise = Noise::new(seed ^ FRICATION_SEED_OFFSET);
        for f in self
            .cascade
            .iter_mut()
            .chain(self.frication.iter_mut().flatten())
        {
            f.reset();
        }
        self.antiformant.reset();
        self.zero_depth = 0.0;
        self.voicing = 0.0;
        self.noise_level = 0.0;
        self.noise_hp = 0.0;
        self.breath = 0.0;
    }

    fn render(&mut self, frame: &VoiceFrame, out: &mut [f32]) {
        let from = formant_target(frame.from.0, frame.from.1);
        let to = formant_target(frame.to.0, frame.to.1);
        let target = shape(
            &mix(&from, &to, frame.blend),
            &mix(&from, &to, frame.level_blend),
        );
        self.render_target(&target, frame, out);
    }
}

impl FormantBackend {
    /// Llena `out` siguiendo un objetivo ya mezclado (`frame` aporta f0, nivel, aire y tensión).
    fn render_target(&mut self, target: &FormantTarget, frame: &VoiceFrame, out: &mut [f32]) {
        let scale = if frame.formant_scale.is_finite() {
            frame.formant_scale.clamp(0.5, 1.5)
        } else {
            1.0
        };
        for k in 0..FORMANT_COUNT {
            let (Some(hz), Some(bw)) = (target.formants.get(k), target.bandwidths.get(k)) else {
                continue;
            };
            let c = self.coefficients(*hz, *bw, scale);
            if let Some(slot) = self.cascade_coefficients.get_mut(k) {
                *slot = c;
            }
        }
        for k in 0..2 {
            let (Some(hz), Some(bw)) = (target.fric_hz.get(k), target.fric_bw.get(k)) else {
                continue;
            };
            let c = self.coefficients(*hz, *bw, scale.sqrt());
            if let Some(slot) = self.frication_coefficients.get_mut(k) {
                *slot = c;
            }
        }
        self.antiformant_coefficients = self.coefficients(target.zero_hz, target.zero_bw, scale);
        let zero_target = target.zero_depth.clamp(0.0, 1.0);
        self.source.set_f0(frame.f0_hz);
        self.source.set_tension(frame.tension);
        let oq = open_quotient(frame.tension);
        let level = if frame.level.is_finite() {
            frame.level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let breath = if frame.breath.is_finite() {
            frame.breath.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.render_samples(
            out,
            oq,
            [
                target.voicing * level,
                target.frication * level,
                target.fric_hp,
                breath,
            ],
            zero_target,
        );
    }

    /// Muestras del bloque con rampas lineales de los niveles `[voz, ruido, paso alto, aire]`.
    fn render_samples(&mut self, out: &mut [f32], oq: f32, targets: [f32; 4], zero: f32) {
        let [voicing, noise_level, noise_hp, breath] = targets;
        let len = out.len().max(1);
        let step = 1.0 / f32::from(u16::try_from(len).unwrap_or(u16::MAX));
        let start = [self.voicing, self.noise_level, self.noise_hp, self.breath];
        let zero_start = self.zero_depth;
        for (i, sample) in out.iter_mut().enumerate() {
            let t = step * f32::from(u16::try_from(i + 1).unwrap_or(u16::MAX));
            let at = |a: f32, b: f32| a + (b - a) * t.min(1.0);
            let voice = at(start[0], voicing);
            let noise = at(start[1], noise_level);
            let high = at(start[2], noise_hp);
            let air = at(start[3], breath);
            let glottis = self.source.next(oq);
            let excitation = voice
                * ((1.0 - air) * glottis.voiced + air * ASPIRATION_GAIN * glottis.aspiration * 4.0);
            let mut y = excitation;
            for (filter, c) in self.cascade.iter_mut().zip(&self.cascade_coefficients) {
                y = filter.process(y, c).low;
            }
            let notch = self
                .antiformant
                .process(y, &self.antiformant_coefficients)
                .band
                * self.antiformant_coefficients.k();
            y -= at(zero_start, zero) * notch;
            let white = self.noise.next_bipolar() * noise;
            let mut fric = white * high;
            for (stages, c) in self.frication.iter_mut().zip(&self.frication_coefficients) {
                let mut band = white;
                for stage in stages {
                    band = stage.process(band, c).band * c.k();
                }
                fric += band;
            }
            let value = y * VOICED_GAIN + fric * FRICATION_GAIN;
            *sample = if value.is_finite() { value } else { 0.0 };
        }
        self.voicing = voicing;
        self.noise_level = noise_level;
        self.noise_hp = noise_hp;
        self.breath = breath;
        self.zero_depth = zero;
    }
}

#[cfg(test)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
mod tests {
    use super::*;
    use crate::constants::SINGER_CONTROL_FRAMES;
    use crate::singer::phones::{Phone, PhonePart};

    fn frame(phone: Phone, level: f32) -> VoiceFrame {
        VoiceFrame {
            from: (phone, PhonePart::Steady),
            to: (phone, PhonePart::Steady),
            blend: 1.0,
            level_blend: 1.0,
            f0_hz: 130.0,
            level,
            breath: 0.0,
            tension: 0.5,
            formant_scale: 1.0,
            ..VoiceFrame::SILENCE
        }
    }

    fn rms(phone: Phone, seconds: f32) -> f32 {
        let sr = SampleRate::for_render(48_000).unwrap();
        let mut backend = FormantBackend::new(sr);
        let blocks = (48_000.0 * seconds) as usize / SINGER_CONTROL_FRAMES;
        let mut sum = 0.0;
        let mut n = 0;
        let mut buf = [0.0; SINGER_CONTROL_FRAMES];
        for b in 0..blocks {
            backend.render(&frame(phone, 1.0), &mut buf);
            if b > blocks / 2 {
                sum += buf.iter().map(|x| x * x).sum::<f32>();
                n += buf.len();
            }
        }
        (sum / n as f32).sqrt()
    }

    #[test]
    fn silence_when_level_is_zero() {
        let sr = SampleRate::for_render(48_000).unwrap();
        let mut backend = FormantBackend::new(sr);
        let mut buf = [1.0; SINGER_CONTROL_FRAMES];
        for _ in 0..10 {
            backend.render(&frame(Phone::A, 0.0), &mut buf);
        }
        assert!(buf.iter().all(|x| x.abs() < 1e-6));
    }

    #[test]
    fn vowels_are_audible_and_bounded() {
        for phone in [Phone::A, Phone::E, Phone::I, Phone::O, Phone::U] {
            let r = rms(phone, 0.5);
            assert!(r > 0.02 && r < 0.6, "{phone:?}: {r}");
        }
    }

    #[test]
    fn fricatives_make_noise_without_voicing() {
        let r = rms(Phone::S, 0.3);
        assert!(r > 0.01, "{r}");
    }
}

/// Calibración de las consonantes (prueba de escucha de la spec 022): color y nivel de cada
/// ruido respecto de la vocal /a/, medidos sobre el motor en estado estable.
#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
mod calibration {
    use super::*;
    use crate::singer::phones::{Phone, PhonePart, formant_target};

    /// Centroide espectral (Hz) y nivel (dB respecto de /a/) de `phone` sostenido.
    fn color(phone: Phone, part: PhonePart) -> (f64, f64) {
        let measure = |phone: Phone, part: PhonePart| {
            let sr = SampleRate::for_render(48_000).unwrap();
            let mut backend = FormantBackend::new(sr);
            let frame = VoiceFrame {
                from: (phone, part),
                to: (phone, part),
                blend: 1.0,
                level_blend: 1.0,
                f0_hz: 130.0,
                level: 1.0,
                breath: 0.0,
                tension: 0.5,
                formant_scale: 1.0,
                ..VoiceFrame::SILENCE
            };
            let mut all = Vec::new();
            let mut buf = [0.0f32; 32];
            for _ in 0..240 {
                backend.render(&frame, &mut buf);
                all.extend_from_slice(&buf);
            }
            let x = &all[3840..3840 + 1024];
            let n = x.len();
            let (mut num, mut den) = (0.0f64, 0.0f64);
            for k in 1..n / 2 {
                let (mut re, mut im) = (0.0f64, 0.0f64);
                for (i, v) in x.iter().enumerate() {
                    let a = -std::f64::consts::TAU * (k * i) as f64 / n as f64;
                    re += f64::from(*v) * a.cos();
                    im += f64::from(*v) * a.sin();
                }
                let power = re * re + im * im;
                num += power * k as f64 * 48_000.0 / n as f64;
                den += power;
            }
            let rms = (all[3840..]
                .iter()
                .map(|v| f64::from(*v).powi(2))
                .sum::<f64>()
                / (all.len() - 3840) as f64)
                .sqrt();
            (num / den, rms)
        };
        let (_, vowel) = measure(Phone::A, PhonePart::Steady);
        let (centroid, rms) = measure(phone, part);
        (centroid, 20.0 * (rms / vowel).log10())
    }

    #[test]
    fn bursts_are_told_apart_by_their_color() {
        let (p, _) = color(Phone::P, PhonePart::Release);
        let (k, _) = color(Phone::K, PhonePart::Release);
        let (t, _) = color(Phone::T, PhonePart::Release);
        assert!(p < 2_200.0, "p {p}");
        assert!((2_000.0..3_200.0).contains(&k), "k {k}");
        assert!(t > 5_000.0, "t {t}");
    }

    #[test]
    fn bursts_are_loud_enough() {
        for (phone, range) in [
            (Phone::P, -17.0..-11.0),
            (Phone::T, -13.0..-7.0),
            (Phone::K, -12.0..-6.0),
        ] {
            let (_, db) = color(phone, PhonePart::Release);
            assert!(range.contains(&db), "{phone:?}: {db} dB");
        }
    }

    #[test]
    fn f_is_weak_and_high_and_j_is_mid() {
        let (f_hz, f_db) = color(Phone::F, PhonePart::Steady);
        let (s_hz, s_db) = color(Phone::S, PhonePart::Steady);
        let (x_hz, x_db) = color(Phone::X, PhonePart::Steady);
        assert!(f_db < s_db - 8.0, "f {f_db} dB, s {s_db} dB");
        assert!(f_hz > 6_000.0 && s_hz > 6_000.0, "f {f_hz}, s {s_hz}");
        assert!(x_hz < 3_500.0 && x_db > f_db + 3.0, "x {x_hz} Hz {x_db} dB");
    }

    /// Energía en una banda, en dB, de `phone` sostenido con su antiformante a `depth`.
    fn band_db(phone: Phone, depth: f32, lo: f64, hi: f64) -> f64 {
        let sr = SampleRate::for_render(48_000).unwrap();
        let mut backend = FormantBackend::new(sr);
        let frame = VoiceFrame {
            from: (phone, PhonePart::Steady),
            to: (phone, PhonePart::Steady),
            blend: 1.0,
            level_blend: 1.0,
            f0_hz: 110.0,
            level: 1.0,
            breath: 0.0,
            tension: 0.5,
            formant_scale: 1.0,
            ..VoiceFrame::SILENCE
        };
        let target = FormantTarget {
            zero_depth: depth,
            ..formant_target(phone, PhonePart::Steady)
        };
        let mut all = Vec::new();
        let mut buf = [0.0f32; 32];
        for _ in 0..300 {
            backend.render_target(&target, &frame, &mut buf);
            all.extend_from_slice(&buf);
        }
        let x = &all[4800..4800 + 4800];
        let n = x.len();
        let mut power = 0.0f64;
        let (k0, k1) = (
            (lo * n as f64 / 48_000.0) as usize,
            (hi * n as f64 / 48_000.0) as usize,
        );
        for k in k0..=k1 {
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (i, v) in x.iter().enumerate() {
                let a = -std::f64::consts::TAU * (k * i) as f64 / n as f64;
                re += f64::from(*v) * a.cos();
                im += f64::from(*v) * a.sin();
            }
            power += re * re + im * im;
        }
        10.0 * power.log10()
    }

    #[test]
    fn nasals_and_l_have_an_antiformant() {
        for phone in [Phone::M, Phone::N, Phone::L] {
            let t = formant_target(phone, PhonePart::Steady);
            assert!(t.zero_depth > 0.5, "{phone:?} sin antiformante");
            let (lo, hi) = (f64::from(t.zero_hz) - 80.0, f64::from(t.zero_hz) + 80.0);
            let dip = band_db(phone, t.zero_depth, lo, hi) - band_db(phone, 0.0, lo, hi);
            assert!(dip < -8.0, "{phone:?}: {dip} dB");
        }
        // Las vocales no tienen antiformante.
        assert!(formant_target(Phone::A, PhonePart::Steady).zero_depth.abs() < f32::EPSILON);
    }

    #[test]
    fn nasals_hum_low_and_steady() {
        for phone in [Phone::M, Phone::N] {
            let (hz, db) = color(phone, PhonePart::Steady);
            assert!(hz < 400.0, "{phone:?}: {hz} Hz");
            assert!((-12.0..-4.0).contains(&db), "{phone:?}: {db} dB");
        }
    }
}
