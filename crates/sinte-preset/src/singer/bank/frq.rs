//! Curvas de altura `.frq` de UTAU (`FREQ0003`, contracts/oto-format.md).

/// Curva de altura: un valor (Hz, 0 = sordo) cada `hop` muestras.
#[derive(Debug, Clone, PartialEq)]
pub struct Frq {
    /// Muestras por valor.
    pub hop: usize,
    /// Alturas.
    pub f0: Vec<f32>,
}

/// Lee un `.frq`; `None` si no es válido o no cubre `samples` muestras (±1 tramo).
pub fn parse(bytes: &[u8], samples: usize) -> Option<Frq> {
    let header = bytes.get(..8)?;
    if header != b"FREQ0003" {
        return None;
    }
    let i32_at = |at: usize| -> Option<i32> {
        Some(i32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    };
    let f64_at = |at: usize| -> Option<f64> {
        Some(f64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
    };
    let hop = usize::try_from(i32_at(8)?).ok()?;
    if !(32..=4096).contains(&hop) {
        return None;
    }
    let n = usize::try_from(i32_at(36)?).ok()?;
    let expected = samples.div_ceil(hop);
    if n == 0 || n.abs_diff(expected) > 1 || bytes.len() < 40 + n * 16 {
        return None;
    }
    let mut f0 = Vec::with_capacity(n);
    for k in 0..n {
        let v = f64_at(40 + k * 16)?;
        if !v.is_finite() || v < 0.0 {
            return None;
        }
        // Alturas de voz (< 10 kHz): caben en f32.
        #[allow(clippy::cast_possible_truncation)]
        f0.push(v as f32);
    }
    Some(Frq { hop, f0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frq(hop: i32, values: &[f64]) -> Vec<u8> {
        let mut b = b"FREQ0003".to_vec();
        b.extend(hop.to_le_bytes());
        b.extend(200.0f64.to_le_bytes());
        b.extend([0u8; 16]);
        b.extend(i32::try_from(values.len()).unwrap().to_le_bytes());
        for v in values {
            b.extend(v.to_le_bytes());
            b.extend(0.5f64.to_le_bytes());
        }
        b
    }

    #[test]
    fn reads_a_curve() {
        let f = parse(&frq(256, &[0.0, 200.0, 201.0]), 700).unwrap();
        assert_eq!((f.hop, f.f0.len()), (256, 3));
        assert!((f.f0[2] - 201.0).abs() < 1e-3);
    }

    #[test]
    fn rejects_bad_files() {
        assert!(parse(b"FREQ0002", 10).is_none());
        assert!(parse(&frq(10, &[1.0]), 10).is_none());
        assert!(parse(&frq(256, &[1.0]), 10_000).is_none());
        assert!(parse(&frq(256, &[f64::NAN]), 200).is_none());
        let mut short = frq(256, &[1.0, 2.0]);
        short.truncate(50);
        assert!(parse(&short, 400).is_none());
    }
}
