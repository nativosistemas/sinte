//! Generador pseudoaleatorio determinista (xorshift64*). Sin estado global ni reservas.

/// Generador de ruido blanco y números aleatorios con semilla explícita.
#[derive(Debug, Clone)]
pub struct Noise {
    state: u64,
}

/// Constante multiplicativa de xorshift64*.
const XORSHIFT_MULTIPLIER: u64 = 0x2545_F491_4F6C_DD1D;
/// Sustituto de la semilla 0 (xorshift no admite estado nulo).
const ZERO_SEED_REPLACEMENT: u64 = 0x9E37_79B9_7F4A_7C15;

impl Noise {
    /// Crea un generador. La semilla 0 se sustituye por una constante (el estado nunca es 0).
    pub const fn new(seed: u64) -> Self {
        let state = if seed == 0 {
            ZERO_SEED_REPLACEMENT
        } else {
            seed
        };
        Self { state }
    }

    /// Siguiente número de 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(XORSHIFT_MULTIPLIER)
    }

    /// Siguiente número de 32 bits (bits altos, de mejor calidad).
    pub fn next_u32(&mut self) -> u32 {
        // Los 32 bits altos caben exactamente en u32.
        #[allow(clippy::cast_possible_truncation)]
        let high = (self.next_u64() >> 32) as u32;
        high
    }

    /// Muestra de ruido blanco uniforme en `[-1, 1)`.
    pub fn next_bipolar(&mut self) -> f32 {
        // 24 bits → exacto en f32; resultado en [0, 1).
        #[allow(clippy::cast_precision_loss)]
        let unit = (self.next_u32() >> 8) as f32 / 16_777_216.0;
        unit.mul_add(2.0, -1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Noise::new(42);
        let mut b = Noise::new(42);
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn different_seeds_differ() {
        assert_ne!(Noise::new(1).next_u64(), Noise::new(2).next_u64());
    }

    #[test]
    fn zero_seed_is_not_stuck() {
        let mut n = Noise::new(0);
        assert_ne!(n.next_u64(), 0);
        assert_ne!(n.next_u64(), n.next_u64());
    }

    #[test]
    fn bipolar_range_and_mean() {
        let mut n = Noise::new(7);
        let mut sum = 0.0_f64;
        for _ in 0..100_000 {
            let x = n.next_bipolar();
            assert!((-1.0..1.0).contains(&x));
            sum += f64::from(x);
        }
        assert!((sum / 100_000.0).abs() < 0.01, "media {sum}");
    }
}
