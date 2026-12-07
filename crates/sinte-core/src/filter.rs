//! Filtro resonante (spec 002): filtro de estado variable (SVF) de 2 polos con topología
//! trapezoidal (TPT, Zavalishin / Simper). Entrega LP, BP y HP a la vez y es estable aunque
//! el corte se module muestra a muestra.
//!
//! RT-safe (Principio I): sin reservas, sin locks y sin caminos de panic.

use crate::constants::{
    FILTER_DENORMAL_FLOOR, FILTER_SATURATION_HEADROOM, FILTER_SATURATION_KNEE,
    KEY_TRACK_CENTER_NOTE, MAX_CUTOFF_RATIO, MAX_FILTER_ENV_OCTAVES, MAX_FILTER_Q, MIN_CUTOFF_HZ,
    MIN_FILTER_Q, PARAM_SMOOTHING_MS, SEMITONES_PER_OCTAVE,
};
use crate::frame::SampleRate;
use crate::params::{FilterParams, FilterType};
use crate::shaper::soft_knee;
use crate::smoother::Smoother;
use std::f64::consts::PI;

/// Q del filtro a partir de la resonancia `0..=1` (escala exponencial de
/// [`MIN_FILTER_Q`] a [`MAX_FILTER_Q`]). Un valor no finito se trata como 0.
pub fn resonance_to_q(resonance: f32) -> f32 {
    let r = if resonance.is_finite() {
        resonance.clamp(0.0, 1.0)
    } else {
        0.0
    };
    MIN_FILTER_Q * (MAX_FILTER_Q / MIN_FILTER_Q).powf(r)
}

/// Corte efectivo en Hz a partir de su logaritmo en base 2, saturado a
/// `[MIN_CUTOFF_HZ, MAX_CUTOFF_RATIO · fs]`.
pub fn effective_cutoff_hz(log2_cutoff: f64, sample_rate: SampleRate) -> f64 {
    let max = MAX_CUTOFF_RATIO * sample_rate.as_f64();
    let hz = log2_cutoff.exp2();
    if hz.is_finite() {
        hz.clamp(f64::from(MIN_CUTOFF_HZ), max)
    } else {
        max
    }
}

/// Ganancia del integrador trapezoidal `g = tan(π·fc/fs)` (corte pre-deformado: la
/// frecuencia de corte digital es exacta). Único punto de conversión `f64 → f32` del filtro.
pub fn svf_gain(cutoff_hz: f64, sample_rate: SampleRate) -> f32 {
    let g = (PI * cutoff_hz / sample_rate.as_f64()).tan();
    // `cutoff_hz ≤ 0,45·fs` ⇒ `g ≤ tan(0,45·π) ≈ 6,3`: cabe en f32 sin desbordar.
    #[allow(clippy::cast_possible_truncation)]
    let g = g as f32;
    g
}

/// Saturación suave impar: lineal hasta [`FILTER_SATURATION_KNEE`] y comprimida después
/// hacia la asíntota `KNEE + HEADROOM` (pendiente continua en la rodilla).
pub fn soft_saturate(x: f32) -> f32 {
    soft_knee(x, FILTER_SATURATION_KNEE, FILTER_SATURATION_HEADROOM)
}

/// Ganancia lineal del prototipo analógico de 2 polos a `freq_hz` (para dibujar la curva de
/// respuesta). El BP está normalizado: ganancia 1 en el corte.
pub fn response_magnitude(filter_type: FilterType, cutoff_hz: f32, q: f32, freq_hz: f32) -> f32 {
    let w = freq_hz.max(0.0) / cutoff_hz.max(f32::MIN_POSITIVE);
    let k = 1.0 / q.max(MIN_FILTER_Q);
    let w2 = w * w;
    let denominator = ((1.0 - w2) * (1.0 - w2) + (k * w) * (k * w)).sqrt();
    let numerator = match filter_type {
        FilterType::LowPass => 1.0,
        FilterType::BandPass => k * w,
        FilterType::HighPass => w2,
    };
    numerator / denominator.max(f32::MIN_POSITIVE)
}

/// Coeficientes del SVF para una ganancia `g` y una `q` dadas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvfCoefficients {
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl SvfCoefficients {
    /// Calcula los coeficientes (`q` se satura a [`MIN_FILTER_Q`] como mínimo).
    pub fn new(g: f32, q: f32) -> Self {
        let k = 1.0 / q.max(MIN_FILTER_Q);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        Self {
            k,
            a1,
            a2,
            a3: g * a2,
        }
    }

    /// Amortiguamiento `k = 1/Q`.
    pub const fn k(&self) -> f32 {
        self.k
    }
}

/// Las tres salidas simultáneas del SVF.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvfOutput {
    /// Paso bajo.
    pub low: f32,
    /// Paso banda (sin normalizar: ganancia de pico `Q`).
    pub band: f32,
    /// Paso alto.
    pub high: f32,
}

/// Estado de un SVF de un canal.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Svf {
    ic1eq: f32,
    ic2eq: f32,
}

impl Svf {
    /// Procesa una muestra.
    pub fn process(&mut self, x: f32, c: &SvfCoefficients) -> SvfOutput {
        let v3 = x - self.ic2eq;
        let v1 = c.a1 * self.ic1eq + c.a2 * v3;
        let v2 = self.ic2eq + c.a2 * self.ic1eq + c.a3 * v3;
        self.ic1eq = flush(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush(2.0 * v2 - self.ic2eq);
        SvfOutput {
            low: v2,
            band: v1,
            high: x - c.k * v1 - v2,
        }
    }

    /// Vacía el estado (silencio).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Anula valores diminutos (denormales) o no finitos del estado.
fn flush(x: f32) -> f32 {
    if x.is_finite() && x.abs() >= FILTER_DENORMAL_FLOOR {
        x
    } else {
        0.0
    }
}

/// Pesos (LP, BP, HP) de cada modo; se suavizan para cambiar de modo sin clics.
const fn mode_weights(filter_type: FilterType) -> [f32; 3] {
    match filter_type {
        FilterType::LowPass => [1.0, 0.0, 0.0],
        FilterType::BandPass => [0.0, 1.0, 0.0],
        FilterType::HighPass => [0.0, 0.0, 1.0],
    }
}

/// `log2` del corte de la perilla (dominio en el que se suaviza y se modula).
fn log2_cutoff(params: &FilterParams) -> f32 {
    params.cutoff_hz.max(MIN_CUTOFF_HZ).log2()
}

/// Filtro estéreo con parámetros suavizados, modulación por envolvente y seguimiento de
/// teclado, fundido entre modos y saturación suave a la salida.
#[derive(Debug, Clone)]
pub struct StereoFilter {
    sample_rate: SampleRate,
    left: Svf,
    right: Svf,
    log2_cutoff: Smoother,
    resonance: Smoother,
    env_amount: Smoother,
    key_track: Smoother,
    weights: [Smoother; 3],
    coefficients: SvfCoefficients,
    /// Octavas efectivas y Q con las que se calcularon `coefficients`.
    cached: Option<(f64, f32)>,
    /// Resonancia y la Q que le corresponde (evita un `powf` por muestra y voz).
    cached_q: (f32, f32),
}

impl StereoFilter {
    /// Filtro en silencio, con los parámetros ya asentados.
    pub fn new(params: &FilterParams, sample_rate: SampleRate) -> Self {
        let s = |v: f32| Smoother::new(v, PARAM_SMOOTHING_MS, sample_rate);
        Self {
            sample_rate,
            left: Svf::default(),
            right: Svf::default(),
            log2_cutoff: s(log2_cutoff(params)),
            resonance: s(params.resonance),
            env_amount: s(params.env_amount),
            key_track: s(params.key_track),
            weights: mode_weights(params.filter_type).map(s),
            coefficients: SvfCoefficients::new(0.0, MIN_FILTER_Q),
            cached: None,
            cached_q: (params.resonance, resonance_to_q(params.resonance)),
        }
    }

    /// Fija los destinos de suavizado.
    pub fn set_targets(&mut self, params: &FilterParams) {
        self.log2_cutoff.set_target(log2_cutoff(params));
        self.resonance.set_target(params.resonance);
        self.env_amount.set_target(params.env_amount);
        self.key_track.set_target(params.key_track);
        for (smoother, weight) in self
            .weights
            .iter_mut()
            .zip(mode_weights(params.filter_type))
        {
            smoother.set_target(weight);
        }
    }

    /// Vacía el estado de ambos canales y asienta los parámetros (al empezar una nota
    /// desde silencio).
    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        // Lo que se movió en silencio no debe oírse como un barrido al empezar la nota.
        self.log2_cutoff.settle();
        self.resonance.settle();
        self.env_amount.settle();
        self.key_track.settle();
        for weight in &mut self.weights {
            weight.settle();
        }
    }

    /// Filtra un frame. `env_level` es el nivel de la envolvente del filtro (`0..=1`), `note`
    /// la nota MIDI que suena (para KEY TRK) y `mod_octaves` una modulación externa del corte
    /// en octavas (LFO).
    pub fn process(
        &mut self,
        l: f32,
        r: f32,
        env_level: f32,
        note: f32,
        mod_octaves: f32,
    ) -> (f32, f32) {
        let octaves = f64::from(self.log2_cutoff.next_sample())
            + f64::from(mod_octaves)
            + f64::from(self.env_amount.next_sample() * MAX_FILTER_ENV_OCTAVES * env_level)
            + f64::from(self.key_track.next_sample() * (note - KEY_TRACK_CENTER_NOTE))
                / SEMITONES_PER_OCTAVE;
        let resonance = self.resonance.next_sample();
        let q = self.q_for(resonance);
        self.update_coefficients(octaves, q);
        let [wl, wb, wh] = self.weights.each_mut().map(Smoother::next_sample);
        let c = self.coefficients;
        let mix = |o: SvfOutput| soft_saturate(wl * o.low + wb * c.k() * o.band + wh * o.high);
        (
            mix(self.left.process(l, &c)),
            mix(self.right.process(r, &c)),
        )
    }

    /// Q de la resonancia dada, recalculada solo cuando la resonancia cambia.
    fn q_for(&mut self, resonance: f32) -> f32 {
        // Igualdad exacta intencionada: caché de un valor ya calculado.
        #[allow(clippy::float_cmp)]
        let unchanged = self.cached_q.0 == resonance;
        if !unchanged {
            self.cached_q = (resonance, resonance_to_q(resonance));
        }
        self.cached_q.1
    }

    /// Recalcula los coeficientes solo si cambian las octavas efectivas o la Q.
    fn update_coefficients(&mut self, octaves: f64, q: f32) {
        // Igualdad exacta intencionada: caché de valores ya calculados.
        #[allow(clippy::float_cmp)]
        let unchanged = self.cached == Some((octaves, q));
        if !unchanged {
            let cutoff = effective_cutoff_hz(octaves, self.sample_rate);
            self.coefficients = SvfCoefficients::new(svf_gain(cutoff, self.sample_rate), q);
            self.cached = Some((octaves, q));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::MAX_CUTOFF_HZ;
    use std::f32::consts::TAU;

    const SR_HZ: u32 = 48_000;

    fn sr() -> SampleRate {
        SampleRate::for_render(SR_HZ).unwrap()
    }

    #[allow(clippy::cast_precision_loss)]
    fn sine(freq_hz: f32, i: usize) -> f32 {
        (TAU * freq_hz * i as f32 / SR_HZ as f32).sin()
    }

    /// Ganancia de pico medida en régimen permanente de una salida del SVF.
    fn measured_gain(
        cutoff_hz: f64,
        q: f32,
        freq_hz: f32,
        pick: impl Fn(&SvfOutput, f32) -> f32,
    ) -> f32 {
        let c = SvfCoefficients::new(svf_gain(cutoff_hz, sr()), q);
        let mut svf = Svf::default();
        let mut peak = 0.0_f32;
        for i in 0..48_000 {
            let out = svf.process(sine(freq_hz, i), &c);
            if i >= 24_000 {
                peak = peak.max(pick(&out, c.k()).abs());
            }
        }
        peak
    }

    fn db(gain: f32) -> f32 {
        20.0 * gain.log10()
    }

    /// Selector de una salida del SVF (recibe también `k` para normalizar el BP).
    type Pick = fn(&SvfOutput, f32) -> f32;

    #[test]
    fn matches_analog_prototype_below_fs_over_8() {
        let cases: [(FilterType, Pick); 3] = [
            (FilterType::LowPass, |o, _| o.low),
            (FilterType::BandPass, |o, k| k * o.band),
            (FilterType::HighPass, |o, _| o.high),
        ];
        for (filter_type, pick) in cases {
            for q in [MIN_FILTER_Q, 4.0] {
                for freq in [100.0, 500.0, 1_000.0, 2_000.0, 4_000.0] {
                    let measured = db(measured_gain(1_000.0, q, freq, pick));
                    let expected = db(response_magnitude(filter_type, 1_000.0, q, freq));
                    assert!(
                        (measured - expected).abs() < 1.0,
                        "{filter_type:?} q={q} f={freq}: {measured:.2} dB vs {expected:.2} dB"
                    );
                }
            }
        }
    }

    #[test]
    fn low_pass_is_minus_3db_at_cutoff_and_12db_per_octave() {
        let lp = |f| db(measured_gain(1_000.0, MIN_FILTER_Q, f, |o, _| o.low));
        assert!((lp(1_000.0) + 3.0).abs() < 0.2);
        assert!(lp(100.0).abs() < 0.1);
        // Una octava más arriba en la zona de rechazo: ≈ −12 dB.
        assert!((lp(4_000.0) - lp(2_000.0) + 12.0).abs() < 1.5);
    }

    #[test]
    fn resonance_raises_the_peak_at_cutoff() {
        let flat = measured_gain(1_000.0, resonance_to_q(0.0), 1_000.0, |o, _| o.low);
        let peaky = measured_gain(1_000.0, resonance_to_q(1.0), 1_000.0, |o, _| o.low);
        assert!((peaky / flat - MAX_FILTER_Q / MIN_FILTER_Q).abs() < 0.5);
    }

    #[test]
    fn resonance_mapping_is_exponential_and_safe() {
        assert!((resonance_to_q(0.0) - MIN_FILTER_Q).abs() < 1e-6);
        assert!((resonance_to_q(1.0) - MAX_FILTER_Q).abs() < 1e-4);
        let mid = resonance_to_q(0.5);
        assert!((mid - (MIN_FILTER_Q * MAX_FILTER_Q).sqrt()).abs() < 1e-3);
        assert!((resonance_to_q(f32::NAN) - MIN_FILTER_Q).abs() < 1e-6);
        assert!((resonance_to_q(7.0) - MAX_FILTER_Q).abs() < 1e-4);
    }

    #[test]
    fn effective_cutoff_is_clamped() {
        let max = MAX_CUTOFF_RATIO * f64::from(SR_HZ);
        assert!((effective_cutoff_hz(10.0, sr()) - 1_024.0).abs() < 1e-9);
        assert!((effective_cutoff_hz(40.0, sr()) - max).abs() < 1e-9);
        assert!((effective_cutoff_hz(-5.0, sr()) - f64::from(MIN_CUTOFF_HZ)).abs() < 1e-9);
        assert!((effective_cutoff_hz(f64::NAN, sr()) - max).abs() < 1e-9);
        assert!((effective_cutoff_hz(f64::INFINITY, sr()) - max).abs() < 1e-9);
    }

    #[test]
    fn soft_saturation_is_transparent_below_knee_and_bounded() {
        for x in [-1.0, -0.5, 0.0, 0.3, 1.0] {
            assert_eq!(soft_saturate(x), x);
        }
        let limit = FILTER_SATURATION_KNEE + FILTER_SATURATION_HEADROOM;
        for x in [1.01, 2.0, 12.0, 1e6] {
            let y = soft_saturate(x);
            assert!(y > 1.0 && y <= limit, "{x} → {y}");
            assert_eq!(soft_saturate(-x), -y, "impar");
        }
        // Continuidad de la pendiente en la rodilla.
        let slope = (soft_saturate(1.0 + 1e-3) - 1.0) / 1e-3;
        assert!((slope - 1.0).abs() < 0.01);
    }

    #[test]
    fn state_flushes_to_exact_zero_after_silence() {
        let c = SvfCoefficients::new(svf_gain(1_000.0, sr()), MAX_FILTER_Q);
        let mut svf = Svf::default();
        svf.process(1.0, &c);
        for _ in 0..200_000 {
            svf.process(0.0, &c);
        }
        assert_eq!(svf, Svf::default());
    }

    #[test]
    fn non_finite_input_does_not_poison_the_state() {
        let c = SvfCoefficients::new(svf_gain(1_000.0, sr()), MIN_FILTER_Q);
        let mut svf = Svf::default();
        svf.process(f32::NAN, &c);
        let out = svf.process(0.5, &c);
        assert!(out.low.is_finite() && out.band.is_finite() && out.high.is_finite());
    }

    fn params(filter_type: FilterType, cutoff_hz: f32) -> FilterParams {
        FilterParams {
            filter_type,
            cutoff_hz,
            ..FilterParams::default()
        }
    }

    /// Pico de salida (canal L) de un seno a `freq` tras asentarse.
    fn stereo_peak(f: &mut StereoFilter, freq: f32, env: f32, note: f32) -> f32 {
        let mut peak = 0.0_f32;
        for i in 0..24_000 {
            let (l, _) = f.process(sine(freq, i), 0.0, env, note, 0.0);
            if i >= 12_000 {
                peak = peak.max(l.abs());
            }
        }
        peak
    }

    #[test]
    fn default_filter_is_nearly_transparent_in_the_audible_band() {
        let mut f = StereoFilter::new(&FilterParams::default(), sr());
        assert!(db(stereo_peak(&mut f, 1_000.0, 0.0, 60.0)).abs() < 0.1);
        assert!(db(stereo_peak(&mut f, 8_000.0, 0.0, 60.0)).abs() < 1.0);
        assert!(
            (f64::from(MAX_CUTOFF_HZ) - effective_cutoff_hz(14.29, sr())).abs() < 50.0,
            "por defecto el corte está a 20 kHz"
        );
    }

    #[test]
    fn envelope_amount_opens_the_filter() {
        let mut f = StereoFilter::new(
            &FilterParams {
                env_amount: 1.0,
                ..params(FilterType::LowPass, 200.0)
            },
            sr(),
        );
        let closed = stereo_peak(&mut f, 3_000.0, 0.0, 60.0);
        let open = stereo_peak(&mut f, 3_000.0, 1.0, 60.0);
        assert!(closed < 0.02, "{closed}");
        assert!(open > 0.9, "{open}");
    }

    #[test]
    fn key_track_follows_the_note() {
        let p = FilterParams {
            key_track: 1.0,
            ..params(FilterType::LowPass, 500.0)
        };
        let mut f = StereoFilter::new(&p, sr());
        // Dos octavas por encima de C4 el corte pasa de 500 Hz a 2 kHz.
        let at_c4 = stereo_peak(&mut f, 2_000.0, 0.0, 60.0);
        let at_c6 = stereo_peak(&mut f, 2_000.0, 0.0, 84.0);
        assert!(at_c4 < 0.1, "{at_c4}");
        assert!((db(at_c6) + 3.0).abs() < 0.3, "{}", db(at_c6));
    }

    #[test]
    fn high_pass_removes_lows() {
        let mut f = StereoFilter::new(&params(FilterType::HighPass, 2_000.0), sr());
        assert!(stereo_peak(&mut f, 100.0, 0.0, 60.0) < 0.01);
        assert!(stereo_peak(&mut f, 10_000.0, 0.0, 60.0) > 0.9);
    }

    #[test]
    fn mode_change_is_click_free() {
        let mut f = StereoFilter::new(&params(FilterType::LowPass, 300.0), sr());
        let mut previous = 0.0;
        let mut max_step = 0.0_f32;
        for i in 0..9_600 {
            if i == 4_800 {
                f.set_targets(&params(FilterType::HighPass, 300.0));
            }
            let (l, _) = f.process(sine(110.0, i), 0.0, 0.0, 60.0, 0.0);
            if i > 100 {
                max_step = max_step.max((l - previous).abs());
            }
            previous = l;
        }
        // Un seno de 110 Hz cambia como mucho ≈ 0,0144 por muestra; un salto de modo
        // sin fundido produciría un escalón de ≈ 0,9.
        assert!(max_step < 0.05, "{max_step}");
    }

    #[test]
    fn resonant_output_stays_bounded() {
        let p = FilterParams {
            resonance: 1.0,
            ..params(FilterType::LowPass, 1_000.0)
        };
        let mut f = StereoFilter::new(&p, sr());
        let limit = FILTER_SATURATION_KNEE + FILTER_SATURATION_HEADROOM;
        for i in 0..24_000 {
            let (l, r) = f.process(sine(1_000.0, i), -sine(1_000.0, i), 0.0, 60.0, 0.0);
            assert!(l.abs() <= limit && r.abs() <= limit);
        }
    }
}
