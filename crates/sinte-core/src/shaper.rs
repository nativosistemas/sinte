//! Conformadores de nivel sin estado (RT-safe).

/// Saturación suave impar con rodilla: lineal hasta `knee` y comprimida después hacia la
/// asíntota `knee + headroom`, con pendiente continua en la rodilla. `headroom` debe ser > 0.
pub fn soft_knee(x: f32, knee: f32, headroom: f32) -> f32 {
    let magnitude = x.abs();
    if magnitude <= knee {
        return x;
    }
    let excess = (magnitude - knee) / headroom;
    (knee + headroom * excess.tanh()).copysign(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_below_knee_and_bounded_above() {
        for x in [-0.9, -0.2, 0.0, 0.5, 0.9] {
            assert_eq!(soft_knee(x, 0.9, 0.1), x);
        }
        for x in [0.95, 2.0, 100.0] {
            let y = soft_knee(x, 0.9, 0.1);
            assert!(y > 0.9 && y <= 1.0, "{x} → {y}");
            assert_eq!(soft_knee(-x, 0.9, 0.1), -y);
        }
        let slope = (soft_knee(0.9 + 1e-4, 0.9, 0.1) - 0.9) / 1e-4;
        assert!((slope - 1.0).abs() < 0.01);
    }
}
