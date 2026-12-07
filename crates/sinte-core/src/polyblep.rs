//! Corrección `PolyBLEP` de 2 muestras para discontinuidades de salto (FR-002).

/// Residuo `PolyBLEP` para una discontinuidad de amplitud 2 situada en `t = 0`.
///
/// `t` ∈ `[0, 1)` es la fase normalizada y `dt` el incremento por muestra.
pub fn poly_blep(t: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        return 0.0;
    }
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Parte fraccionaria en `[0, 1)` de un valor ya cercano a ese rango.
pub fn wrap_unit(t: f32) -> f32 {
    let w = t - t.floor();
    if w >= 1.0 { 0.0 } else { w }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_away_from_discontinuity() {
        assert_eq!(poly_blep(0.5, 0.01), 0.0);
    }

    #[test]
    fn continuous_across_the_wrap() {
        let dt = 0.01;
        // Justo antes y justo después del salto el residuo tiende a los mismos extremos opuestos.
        assert!((poly_blep(0.0, dt) + 1.0).abs() < 1e-6);
        assert!((poly_blep(1.0 - 1e-7, dt) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn degenerate_dt_is_zero() {
        assert_eq!(poly_blep(0.0, 0.0), 0.0);
    }

    #[test]
    fn wrap_unit_range() {
        assert_eq!(wrap_unit(1.25), 0.25);
        assert_eq!(wrap_unit(-0.25), 0.75);
        assert!(wrap_unit(0.999_999_9) < 1.0);
    }
}
