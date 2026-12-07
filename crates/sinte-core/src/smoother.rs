//! Suavizador one-pole para evitar "zipper noise" (FR-007).

use crate::constants::SMOOTHER_SNAP_EPSILON;
use crate::frame::SampleRate;

/// Suavizador exponencial de un polo.
#[derive(Debug, Clone)]
pub struct Smoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl Smoother {
    /// Crea un suavizador con constante de tiempo `time_ms` ya en su valor `initial`.
    pub fn new(initial: f32, time_ms: f32, sample_rate: SampleRate) -> Self {
        let tau_samples = f64::from(time_ms.max(0.0)) * sample_rate.as_f64() / 1000.0;
        let coeff = if tau_samples <= 0.0 {
            1.0
        } else {
            1.0 - (-1.0 / tau_samples).exp()
        };
        #[allow(clippy::cast_possible_truncation)]
        let coeff = coeff as f32;
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    /// Fija el valor destino. Valores no finitos se ignoran.
    pub fn set_target(&mut self, target: f32) {
        if target.is_finite() {
            self.target = target;
        }
    }

    /// Salta inmediatamente al destino (y lo fija).
    pub fn reset(&mut self, value: f32) {
        if value.is_finite() {
            self.current = value;
            self.target = value;
        }
    }

    /// Avanza una muestra y devuelve el valor suavizado.
    ///
    /// Salta al destino si la diferencia es despreciable o si el paso ya no cambia el valor
    /// en `f32` (estancamiento por precisión), garantizando que siempre converge.
    pub fn next_sample(&mut self) -> f32 {
        let diff = self.target - self.current;
        let stepped = self.current + diff * self.coeff;
        // Igualdad exacta intencionada: detecta que el paso es menor que un ulp.
        #[allow(clippy::float_cmp)]
        let stalled = stepped == self.current;
        self.current = if diff.abs() < SMOOTHER_SNAP_EPSILON || stalled {
            self.target
        } else {
            stepped
        };
        self.current
    }

    /// Salta al destino actual (sin cambiarlo).
    pub fn settle(&mut self) {
        self.current = self.target;
    }

    /// Valor actual sin avanzar.
    pub fn current(&self) -> f32 {
        self.current
    }

    /// `true` si ya alcanzó el destino.
    pub fn is_settled(&self) -> bool {
        // Igualdad exacta intencionada: `next` copia el destino al converger.
        #[allow(clippy::float_cmp)]
        let settled = self.current == self.target;
        settled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap()
    }

    #[test]
    fn reaches_63_percent_after_one_time_constant() {
        let mut s = Smoother::new(0.0, 10.0, sr());
        s.set_target(1.0);
        for _ in 0..480 {
            s.next_sample();
        }
        assert!((s.current() - 0.632).abs() < 0.01, "{}", s.current());
    }

    #[test]
    fn eventually_settles_exactly() {
        let mut s = Smoother::new(0.0, 10.0, sr());
        s.set_target(0.8);
        for _ in 0..48_000 {
            s.next_sample();
        }
        assert!(s.is_settled());
        assert_eq!(s.current(), 0.8);
    }

    #[test]
    fn settles_for_large_values_despite_f32_precision() {
        let mut s = Smoother::new(0.0, 10.0, sr());
        s.set_target(24.0);
        for _ in 0..48_000 {
            s.next_sample();
        }
        assert!(s.is_settled());
    }

    #[test]
    fn ignores_non_finite_target() {
        let mut s = Smoother::new(0.5, 10.0, sr());
        s.set_target(f32::NAN);
        assert_eq!(s.next_sample(), 0.5);
    }

    #[test]
    fn zero_time_jumps_immediately() {
        let mut s = Smoother::new(0.0, 0.0, sr());
        s.set_target(1.0);
        assert_eq!(s.next_sample(), 1.0);
    }

    #[test]
    fn reset_jumps() {
        let mut s = Smoother::new(0.0, 10.0, sr());
        s.reset(0.3);
        assert!(s.is_settled());
        assert_eq!(s.next_sample(), 0.3);
    }
}
