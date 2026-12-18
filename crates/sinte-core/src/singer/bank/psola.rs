//! Reproductor de un fragmento con TD-PSOLA (research R5): cada grano (dos períodos con ventana
//! de Hann) se toma de la marca de análisis que corresponde a la posición actual y se vuelve a
//! colocar al período de la altura pedida. La zona fija avanza a velocidad 1; el resto se estira
//! para llenar la nota y, al final, se sostiene repitiendo el tramo estable.
//!
//! RT-safe: estado de tamaño fijo, sin reservas, lecturas con `get`.

use super::{Fragment, Mark, VoiceBank};
use crate::constants::PSOLA_HOLD_MS;

/// Largo del anillo de salida (≥ dos granos del período más largo a 192 kHz).
const RING: usize = 16_384;
/// Medio grano máximo, en muestras de salida (cabe dos veces en el anillo).
const MAX_HALF_GRAIN: f64 = 8_000.0;
/// Velocidad de estiramiento cuando no se sabe cuánto dura la nota.
pub const DEFAULT_STRETCH: f64 = 0.5;

/// Reproduce un fragmento del banco.
#[derive(Debug, Clone)]
pub struct FragmentPlayer {
    fragment: Option<Fragment>,
    /// Posición de análisis, en muestras del fragmento desde `start`.
    pos: f64,
    /// Tiempo de salida (muestras) del centro del próximo grano.
    next_grain: f64,
    /// Tiempo de salida actual.
    t: u64,
    ring: Box<[f32]>,
    gain: f32,
    gain_step: f32,
    gain_target: f32,
    /// Velocidad de la zona estirable (1 = tiempo real).
    stretch: f64,
    /// Sentido del vaivén en el sostén.
    holding_back: bool,
}

impl Default for FragmentPlayer {
    fn default() -> Self {
        Self {
            fragment: None,
            pos: 0.0,
            next_grain: 0.0,
            t: 0,
            ring: vec![0.0; RING].into_boxed_slice(),
            gain: 0.0,
            gain_step: 0.0,
            gain_target: 0.0,
            stretch: DEFAULT_STRETCH,
            holding_back: false,
        }
    }
}

/// Lectura interpolada (Hermite de 4 puntos) de `x` en `at`; fuera de rango, 0.
fn hermite(x: &[f32], at: f64) -> f32 {
    if !at.is_finite() || at < 1.0 {
        return 0.0;
    }
    let base = at.floor();
    let frac = f32_of(at - base);
    let i = usize_of(base);
    let (Some(xm1), Some(x0), Some(x1), Some(x2)) =
        (x.get(i - 1), x.get(i), x.get(i + 1), x.get(i + 2))
    else {
        return 0.0;
    };
    let c0 = *x0;
    let c1 = 0.5 * (x1 - xm1);
    let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
    let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}

impl FragmentPlayer {
    /// `true` mientras suena (o se está apagando).
    pub fn is_active(&self) -> bool {
        self.fragment.is_some() && (self.gain > 0.0 || self.gain_target > 0.0)
    }

    /// Ganancia actual (para elegir qué reproductor reemplazar).
    pub const fn gain(&self) -> f32 {
        self.gain
    }

    /// Empieza `fragment` saltando `skip` muestras del fragmento (entrada tarde), con un fundido de
    /// entrada de `fade` muestras de salida.
    pub fn start(&mut self, fragment: Fragment, skip: u32, fade: u32) {
        self.fragment = Some(fragment);
        self.pos = f64::from(skip.min(fragment.len.saturating_sub(1)));
        self.next_grain = 0.0;
        self.t = 0;
        self.ring.fill(0.0);
        self.holding_back = false;
        self.stretch = DEFAULT_STRETCH;
        if fade == 0 {
            self.gain = 1.0;
            self.gain_step = 0.0;
        } else {
            self.gain = 0.0;
            self.gain_step = 1.0 / f32_of(f64::from(fade));
        }
        self.gain_target = 1.0;
    }

    /// Se apaga en `fade` muestras de salida.
    pub fn fade_out(&mut self, fade: u32) {
        self.gain_target = 0.0;
        self.gain_step = if fade == 0 {
            self.gain
        } else {
            self.gain / f32_of(f64::from(fade))
        };
    }

    /// Corta sin fundido.
    pub fn stop(&mut self) {
        self.fragment = None;
        self.gain = 0.0;
        self.gain_target = 0.0;
    }

    /// Velocidad de la zona estirable para que el fragmento llegue a su final (menos el sostén) en
    /// `remaining_out` muestras de salida.
    pub fn aim(&mut self, remaining_out: Option<u64>, out_rate: f64) {
        let Some(f) = self.fragment else { return };
        let stretch = remaining_out.map_or(DEFAULT_STRETCH, |left| {
            let rate = f64::from(f.rate_hz);
            let hold = rate * f64::from(PSOLA_HOLD_MS) / 1000.0;
            let to_go = (f64::from(f.len) - hold - self.pos).max(0.0);
            let time = u64_to_f64(left.max(1)) * rate / out_rate;
            to_go / time
        });
        self.stretch = stretch.clamp(0.1, 2.0);
    }

    /// Suma al buffer `out` las muestras del fragmento a la altura `f0_hz`, con salida a
    /// `out_rate` Hz.
    pub fn render_add(&mut self, bank: &VoiceBank, f0_hz: f64, out_rate: f64, out: &mut [f32]) {
        let Some(fragment) = self.fragment else {
            return;
        };
        let marks = bank.marks_of(&fragment);
        let samples = bank.samples();
        let rate = f64::from(fragment.rate_hz);
        let step = rate / out_rate;
        let hold = rate * f64::from(PSOLA_HOLD_MS) / 1000.0;
        let len = f64::from(fragment.len);
        let fixed = f64::from(fragment.fixed);
        for y in out.iter_mut() {
            let now = u64_to_f64(self.t);
            if now >= self.next_grain - 0.5 {
                self.place_grain(&fragment, marks, samples, f0_hz, out_rate, now);
            }
            let slot = usize_of(u64_to_f64(self.t % RING as u64));
            let value = self.ring.get_mut(slot).map_or(0.0, std::mem::take);
            // Ganancia con fundido.
            if self.gain < self.gain_target {
                self.gain = (self.gain + self.gain_step).min(self.gain_target);
            } else if self.gain > self.gain_target {
                self.gain = (self.gain - self.gain_step).max(self.gain_target);
            }
            *y += value * self.gain;
            self.t += 1;
            // Avance de la posición de análisis.
            let speed = if self.pos < fixed { 1.0 } else { self.stretch };
            let end = (len - 2.0).max(0.0);
            let hold_start = (end - hold).max(fixed.min(end));
            if self.holding_back {
                self.pos -= step * speed.max(0.3);
                if self.pos <= hold_start {
                    self.holding_back = false;
                }
            } else {
                self.pos += step * speed;
                if self.pos >= end {
                    self.pos = end;
                    self.holding_back = end > hold_start;
                }
            }
        }
        if self.gain <= 0.0 && self.gain_target <= 0.0 {
            self.fragment = None;
        }
    }

    /// Coloca el grano de la marca más cercana a la posición de análisis, centrado en `now` más
    /// medio grano, y programa el siguiente.
    fn place_grain(
        &mut self,
        fragment: &Fragment,
        marks: &[Mark],
        samples: &[f32],
        f0_hz: f64,
        out_rate: f64,
        now: f64,
    ) {
        let rate = f64::from(fragment.rate_hz);
        let step = rate / out_rate;
        let at = f64::from(fragment.start) + self.pos;
        let Some(mark) = nearest(marks, at) else {
            // Sin marcas: un grano fijo de 5 ms copiado tal cual.
            self.next_grain = now + out_rate * 0.005;
            return;
        };
        let half_out = (f64::from(mark.period) / step).clamp(2.0, MAX_HALF_GRAIN);
        let spacing = if mark.voiced && f0_hz.is_finite() && f0_hz > 1.0 {
            (out_rate / f0_hz).clamp(2.0, half_out * 2.0)
        } else {
            half_out
        };
        let norm = f32_of((spacing / half_out).clamp(0.25, 1.5));
        let n = usize_of(2.0 * half_out);
        let start = self.t;
        for k in 0..n {
            let x = f64::from(u32::try_from(k).unwrap_or(u32::MAX));
            let w = 0.5 - 0.5 * (std::f64::consts::TAU * x / (2.0 * half_out)).cos();
            let src = f64::from(mark.pos) + (x - half_out) * step;
            let v = hermite(samples, src) * f32_of(w) * norm;
            let slot = usize_of(u64_to_f64((start + k as u64) % RING as u64));
            if let Some(r) = self.ring.get_mut(slot) {
                *r += v;
            }
        }
        // El centro del grano quedó en `now + half_out`; el próximo, un período después.
        self.next_grain = now + spacing;
    }
}

/// Marca más cercana a `at` (posición absoluta en las muestras del banco).
fn nearest(marks: &[Mark], at: f64) -> Option<Mark> {
    let i = marks.partition_point(|m| f64::from(m.pos) < at);
    let after = marks.get(i).copied();
    let before = i.checked_sub(1).and_then(|j| marks.get(j)).copied();
    match (before, after) {
        (Some(b), Some(a)) => {
            if at - f64::from(b.pos) <= f64::from(a.pos) - at {
                Some(b)
            } else {
                Some(a)
            }
        }
        (b, a) => b.or(a),
    }
}

/// `f64` finito y acotado (señal, ganancias) a `f32`.
fn f32_of(v: f64) -> f32 {
    // Valores de audio y fracciones en [-2, 2]: caben en f32.
    #[allow(clippy::cast_possible_truncation)]
    let r = v as f32;
    r
}

/// `f64` no negativo y acotado (índices de muestra) a `usize`.
fn usize_of(v: f64) -> usize {
    // Índices < 2^52 comprobados por el llamador con `get`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let r = if v.is_finite() && v > 0.0 {
        v as usize
    } else {
        0
    };
    r
}

/// Contador de muestras a `f64` (exacto hasta 2^53).
fn u64_to_f64(v: u64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let r = v as f64;
    r
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::many_single_char_names
)]
mod tests {
    use super::*;
    use crate::singer::bank::pitch::period_marks;
    use crate::singer::bank::{BankParts, FragmentSpec};

    /// Banco de un fragmento: un tren de pulsos con formante (la voz de prueba) a `f0`.
    fn bank(f0: f32, rate: u32, seconds: f32) -> VoiceBank {
        let n = (rate as f32 * seconds) as usize;
        let period = rate as f32 / f0;
        let mut x = vec![0.0f32; n];
        // Pulso glótico filtrado por un resonador en 700 Hz.
        let (r, w) = (0.97f32, std::f32::consts::TAU * 700.0 / rate as f32);
        let (mut y1, mut y2) = (0.0f32, 0.0f32);
        for (i, v) in x.iter_mut().enumerate() {
            let pulse = if (i as f32 % period) < 1.0 { 1.0 } else { 0.0 };
            let y = pulse + 2.0 * r * w.cos() * y1 - r * r * y2;
            y2 = y1;
            y1 = y;
            *v = y * 0.05;
        }
        let f0s = vec![f0; n / 256 + 1];
        let marks = period_marks(&x, rate, &f0s, 256, 0);
        VoiceBank::new(BankParts {
            name: "prueba".into(),
            scheme: None,
            pitches: vec![],
            samples: x,
            fragments: vec![FragmentSpec {
                alias: "a".into(),
                pitch: 0,
                start: 0,
                len: n as u32,
                fixed: (rate / 20),
                preutterance: 0,
                overlap: 0,
                rate_hz: rate,
                marks,
            }],
        })
        .unwrap()
    }

    fn render(bank: &VoiceBank, f0: f64, out_rate: f64, seconds: f64) -> Vec<f32> {
        let mut p = FragmentPlayer::default();
        let frag = *bank.fragments.first().unwrap();
        p.start(frag, 0, 0);
        let mut out = vec![0.0; (out_rate * seconds) as usize];
        for chunk in out.chunks_mut(32) {
            p.render_add(bank, f0, out_rate, chunk);
        }
        out
    }

    /// Período dominante por autocorrelación.
    fn pitch(x: &[f32], rate: f64) -> f64 {
        let (lo, hi) = ((rate / 1000.0) as usize, (rate / 60.0) as usize);
        let mut best = (0, f32::MIN);
        for lag in lo..hi {
            let c: f32 = x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum();
            if c > best.1 {
                best = (lag, c);
            }
        }
        rate / best.0 as f64
    }

    #[test]
    fn shifts_pitch_within_10_cents() {
        let b = bank(220.0, 44_100, 1.0);
        for (want, out_rate) in [(220.0, 48_000.0), (330.0, 48_000.0), (165.0, 44_100.0)] {
            let y = render(&b, want, out_rate, 0.8);
            let got = pitch(
                &y[(out_rate * 0.3) as usize..(out_rate * 0.6) as usize],
                out_rate,
            );
            let cents = 1200.0 * (got / want).log2();
            assert!(cents.abs() < 10.0, "{want}: {got} ({cents} cents)");
        }
    }

    #[test]
    fn output_is_finite_and_bounded_and_sustains() {
        let b = bank(200.0, 44_100, 0.4);
        // Más largo que el fragmento: el sostén sigue sonando.
        let y = render(&b, 200.0, 48_000.0, 1.5);
        assert!(y.iter().all(|v| v.is_finite() && v.abs() < 2.0));
        let tail: f32 = y[y.len() - 4800..].iter().map(|v| v * v).sum();
        assert!(tail > 0.0);
    }

    #[test]
    fn fades_out_to_silence() {
        let b = bank(200.0, 44_100, 0.5);
        let mut p = FragmentPlayer::default();
        p.start(*b.fragments.first().unwrap(), 0, 100);
        let mut buf = vec![0.0; 4800];
        p.render_add(&b, 200.0, 48_000.0, &mut buf);
        p.fade_out(480);
        let mut buf = vec![0.0; 960];
        p.render_add(&b, 200.0, 48_000.0, &mut buf);
        assert!(!p.is_active());
        assert!(buf[500..].iter().all(|v| *v == 0.0));
    }
}
