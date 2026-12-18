//! Tiempos de los fonemas (research R7): cuánto dura cada parte de cada fonema y cómo se reparte
//! un grupo de consonantes en una ventana de tiempo. Funciones puras, sin reservas.

use super::phones::{Phone, PhoneClass, PhonePart};
use crate::constants::{TAP_MS, TRILL_GAP_MS, TRILL_TAPS};
use crate::frame::SampleRate;

/// Partes máximas de un fonema (la /r/: 3 golpes y 2 vocales neutras).
pub const MAX_PARTS: usize = 2 * TRILL_TAPS - 1;
/// Tramos máximos de un plan (coda + ataque de hasta 16 fonemas de 5 partes).
pub const PLAN_CAPACITY: usize = 96;

/// Un tramo de la línea de tiempo: desde `at` suena `phone` en su parte `part`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    /// Frame absoluto en que empieza.
    pub at: u64,
    /// Fonema (sin resolver el yeísmo).
    pub phone: Phone,
    /// Parte del fonema.
    pub part: PhonePart,
}

/// Partes de un fonema con su duración nominal en ms.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parts {
    items: [(PhonePart, f32); MAX_PARTS],
    len: usize,
}

impl Parts {
    /// Las partes en orden.
    pub fn as_slice(&self) -> &[(PhonePart, f32)] {
        self.items.get(..self.len).unwrap_or(&[])
    }

    /// Duración total en ms.
    pub fn total_ms(&self) -> f32 {
        self.as_slice().iter().map(|(_, ms)| ms).sum()
    }
}

/// Partes de `phone` (data-model, tabla de fonemas). Las vocales no tienen duración propia.
pub fn parts(phone: Phone) -> Parts {
    let mut items = [(PhonePart::Steady, 0.0); MAX_PARTS];
    let total = phone.nominal_ms();
    let len = match phone.class() {
        PhoneClass::Stop | PhoneClass::Affricate => {
            let closure = phone.closure_ms();
            items[0] = (PhonePart::Closure, closure);
            items[1] = (PhonePart::Release, (total - closure).max(0.0));
            2
        }
        PhoneClass::Tap => {
            items[0] = (PhonePart::Closure, TAP_MS);
            1
        }
        PhoneClass::Trill => {
            for (k, slot) in items.iter_mut().enumerate() {
                *slot = if k % 2 == 0 {
                    (PhonePart::Closure, TAP_MS)
                } else {
                    (PhonePart::Steady, TRILL_GAP_MS)
                };
            }
            MAX_PARTS
        }
        _ => {
            items[0] = (PhonePart::Steady, total);
            1
        }
    };
    Parts { items, len }
}

/// Duración nominal de un grupo de fonemas, en frames.
pub fn nominal_frames(phones: &[Phone], sample_rate: SampleRate) -> u64 {
    let ms: f32 = phones.iter().map(|p| parts(*p).total_ms()).sum();
    u64::from(sample_rate.samples_for_ms(ms))
}

/// Plan de tramos de tamaño fijo.
#[derive(Debug, Clone)]
pub struct Plan {
    segments: [Segment; PLAN_CAPACITY],
    len: usize,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            segments: [Segment {
                at: 0,
                phone: Phone::A,
                part: PhonePart::Steady,
            }; PLAN_CAPACITY],
            len: 0,
        }
    }
}

impl Plan {
    /// Vacía el plan.
    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Agrega un tramo (si no cabe, se descarta).
    pub fn push(&mut self, segment: Segment) {
        if let Some(slot) = self.segments.get_mut(self.len) {
            *slot = segment;
            self.len += 1;
        }
    }

    /// Los tramos en orden.
    pub fn as_slice(&self) -> &[Segment] {
        self.segments.get(..self.len).unwrap_or(&[])
    }
}

/// Reparte `phones` en `[start, end)` en proporción a su duración nominal y agrega sus tramos a
/// `plan`. Si la ventana es más corta que lo nominal, todo se comprime en la misma proporción.
pub fn place(phones: &[Phone], start: u64, end: u64, plan: &mut Plan) {
    let window = end.saturating_sub(start);
    let nominal: f32 = phones.iter().map(|p| parts(*p).total_ms()).sum();
    if phones.is_empty() || window == 0 || nominal <= 0.0 {
        return;
    }
    let mut elapsed_ms = 0.0;
    for phone in phones {
        for (part, ms) in parts(*phone).as_slice() {
            let at = start + scaled(elapsed_ms / nominal, window);
            plan.push(Segment {
                at,
                phone: *phone,
                part: *part,
            });
            elapsed_ms += ms;
        }
    }
}

/// `fraction · window` en frames (fracción en `[0, 1]`).
fn scaled(fraction: f32, window: u64) -> u64 {
    let f = f64::from(fraction.clamp(0.0, 1.0));
    // Producto ≤ `window`: cabe en u64.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let frames = (f * window as f64).floor() as u64;
    frames
}

/// Inicio de una ventana de consonantes de duración nominal `nominal` que termina en `end`, sin
/// empezar antes de `earliest` ni durar más de `max_lead`.
pub const fn window_start(nominal: u64, end: u64, earliest: u64, max_lead: u64) -> u64 {
    let lead = if nominal < max_lead {
        nominal
    } else {
        max_lead
    };
    let start = end.saturating_sub(lead);
    if start < earliest {
        if earliest < end { earliest } else { end }
    } else {
        start
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap()
    }

    #[test]
    fn stops_have_closure_and_release() {
        let p = parts(Phone::T);
        assert_eq!(p.as_slice().len(), 2);
        assert_eq!(p.as_slice()[0].0, PhonePart::Closure);
        assert!((p.total_ms() - 55.0).abs() < 1e-3);
    }

    #[test]
    fn the_trill_has_three_taps() {
        let p = parts(Phone::Trill);
        let taps = p
            .as_slice()
            .iter()
            .filter(|(part, _)| *part == PhonePart::Closure)
            .count();
        assert_eq!(taps, TRILL_TAPS);
        assert!((p.total_ms() - 110.0).abs() < 1e-3);
    }

    #[test]
    fn consonants_fill_the_window_in_order() {
        let mut plan = Plan::default();
        // «s» (100 ms) + «t» (40 + 15 ms) en 155 ms nominales a 48 kHz = 7440 frames.
        place(&[Phone::S, Phone::T], 1000, 8440, &mut plan);
        let s = plan.as_slice();
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].at, 1000);
        // Las fracciones de ms se redondean hacia abajo: ±1 frame.
        assert_eq!(s[1].part, PhonePart::Closure);
        assert!(s[1].at.abs_diff(1000 + 4800) <= 1, "{}", s[1].at);
        assert_eq!(s[2].part, PhonePart::Release);
        assert!(s[2].at.abs_diff(1000 + 4800 + 1920) <= 1, "{}", s[2].at);
    }

    #[test]
    fn a_short_window_compresses_in_proportion() {
        let mut plan = Plan::default();
        place(&[Phone::S, Phone::T], 0, 3720, &mut plan);
        let s = plan.as_slice();
        assert!(s[1].at.abs_diff(2400) <= 1, "{}", s[1].at);
    }

    #[test]
    fn window_start_respects_limits() {
        // Nominal 100, termina en 1000: empieza en 900.
        assert_eq!(window_start(100, 1000, 0, 500), 900);
        // Adelanto máximo de 50.
        assert_eq!(window_start(100, 1000, 0, 50), 950);
        // No antes de `earliest`.
        assert_eq!(window_start(100, 1000, 960, 500), 960);
        // `earliest` después del final: ventana vacía en `end`.
        assert_eq!(window_start(100, 1000, 2000, 500), 1000);
        assert_eq!(nominal_frames(&[Phone::S], sr()), 4800);
    }
}
