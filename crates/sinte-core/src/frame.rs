//! Frames estéreo y frecuencia de muestreo validada.

use crate::constants::{
    MAX_DEVICE_SAMPLE_RATE_HZ, MIN_DEVICE_SAMPLE_RATE_HZ, SUPPORTED_SAMPLE_RATES_HZ,
};
use thiserror::Error;

/// Un frame de audio estéreo en `f32`, rango nominal `[-1, 1]`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StereoFrame {
    /// Canal izquierdo.
    pub l: f32,
    /// Canal derecho.
    pub r: f32,
}

impl StereoFrame {
    /// Frame en silencio.
    pub const SILENCE: Self = Self { l: 0.0, r: 0.0 };

    /// Crea un frame a partir de sus dos canales.
    pub const fn new(l: f32, r: f32) -> Self {
        Self { l, r }
    }

    /// Mezcla mono `(L + R) / 2`.
    pub fn mono(self) -> f32 {
        f32::midpoint(self.l, self.r)
    }

    /// Devuelve el frame saneado: `NaN`/`inf` → 0 y saturado a `[-1, 1]`.
    #[must_use]
    pub fn sanitized(self) -> Self {
        Self {
            l: sanitize_sample(self.l),
            r: sanitize_sample(self.r),
        }
    }
}

/// Sustituye valores no finitos por 0 y satura a `[-1, 1]`.
pub fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// Error al construir una [`SampleRate`].
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SampleRateError {
    /// La frecuencia no está en la lista blanca del render offline.
    #[error("frecuencia de muestreo no soportada: {0} Hz (admitidas: 44100, 48000, 88200, 96000)")]
    Unsupported(u32),
    /// La frecuencia del dispositivo está fuera del rango aceptado.
    #[error("frecuencia de muestreo del dispositivo fuera de rango: {0} Hz")]
    OutOfRange(u32),
}

/// Frecuencia de muestreo validada (Hz).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRate(u32);

impl SampleRate {
    /// Valida una frecuencia para render offline (lista blanca estricta).
    ///
    /// # Errors
    /// [`SampleRateError::Unsupported`] si no está en la lista blanca.
    pub fn for_render(hz: u32) -> Result<Self, SampleRateError> {
        if SUPPORTED_SAMPLE_RATES_HZ.contains(&hz) {
            Ok(Self(hz))
        } else {
            Err(SampleRateError::Unsupported(hz))
        }
    }

    /// Valida la frecuencia que reporta un dispositivo de audio.
    ///
    /// # Errors
    /// [`SampleRateError::OutOfRange`] si está fuera de `[8 kHz, 384 kHz]`.
    pub fn for_device(hz: u32) -> Result<Self, SampleRateError> {
        if (MIN_DEVICE_SAMPLE_RATE_HZ..=MAX_DEVICE_SAMPLE_RATE_HZ).contains(&hz) {
            Ok(Self(hz))
        } else {
            Err(SampleRateError::OutOfRange(hz))
        }
    }

    /// Valor en Hz.
    pub const fn hz(self) -> u32 {
        self.0
    }

    /// Valor en Hz como `f64`.
    pub fn as_f64(self) -> f64 {
        f64::from(self.0)
    }

    /// Número de muestras (redondeado, mínimo 1) que dura `ms` milisegundos.
    pub fn samples_for_ms(self, ms: f32) -> u32 {
        let samples = (f64::from(ms) * self.as_f64() / 1000.0).round();
        // Rango acotado: ms es una constante pequeña y positiva.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = samples.clamp(1.0, f64::from(u32::MAX)) as u32;
        samples
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_rate_accepts_whitelist_only() {
        assert_eq!(SampleRate::for_render(48_000).unwrap().hz(), 48_000);
        assert_eq!(
            SampleRate::for_render(22_050),
            Err(SampleRateError::Unsupported(22_050))
        );
    }

    #[test]
    fn device_rate_has_bounds() {
        assert!(SampleRate::for_device(8_000).is_ok());
        assert!(SampleRate::for_device(7_999).is_err());
        assert!(SampleRate::for_device(400_000).is_err());
    }

    #[test]
    fn samples_for_ms_rounds_and_is_never_zero() {
        let sr = SampleRate::for_render(48_000).unwrap();
        assert_eq!(sr.samples_for_ms(5.0), 240);
        assert_eq!(sr.samples_for_ms(0.0), 1);
    }

    #[test]
    fn sanitize_replaces_non_finite_and_clamps() {
        let f = StereoFrame::new(f32::NAN, 3.0).sanitized();
        assert_eq!(f, StereoFrame::new(0.0, 1.0));
        assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
        assert_eq!(sanitize_sample(-0.5), -0.5);
    }

    #[test]
    fn mono_is_average() {
        assert!((StereoFrame::new(1.0, 0.0).mono() - 0.5).abs() < f32::EPSILON);
    }
}
