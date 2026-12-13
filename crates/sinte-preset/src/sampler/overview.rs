//! Resumen de la forma de onda para el panel (`WaveView`): `SAMPLE_OVERVIEW_POINTS` pares
//! (mínimo, máximo) sobre la mezcla de canales.

use sinte_core::constants::SAMPLE_OVERVIEW_POINTS;
use sinte_core::sampler::SampleBuffer;

/// Pares (mínimo, máximo) de la mezcla `(L + R) / 2`, de izquierda a derecha.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SampleOverview {
    /// Un par por columna; vacío si no hay sample.
    pub points: Vec<(f32, f32)>,
}

impl SampleOverview {
    /// Calcula el resumen de `buffer` (fuera del hilo de audio).
    pub fn of(buffer: &SampleBuffer) -> Self {
        let frames = u64::from(buffer.frames());
        let columns = SAMPLE_OVERVIEW_POINTS as u64;
        let points = (0..columns)
            .map(|column| {
                let first = column * frames / columns;
                // Cada columna tiene al menos un frame, aunque el sample sea corto.
                let last = ((column + 1) * frames / columns).max(first + 1).min(frames);
                let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
                for frame in first..last {
                    let x = usize::try_from(frame).map_or(0.0, |i| buffer.frame(i).mono());
                    low = low.min(x);
                    high = high.max(x);
                }
                if low > high { (0.0, 0.0) } else { (low, high) }
            })
            .collect();
        Self { points }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::sampler::Channels;

    fn buffer(data: Vec<f32>) -> SampleBuffer {
        SampleBuffer::new(Channels::Mono, 48_000, data.into()).unwrap()
    }

    #[test]
    fn full_scale_sine_reaches_plus_minus_one() {
        let data: Vec<f32> = (0..48_000_u16)
            .map(|i| (std::f32::consts::TAU * f32::from(i % 48) / 48.0).sin())
            .collect();
        let overview = SampleOverview::of(&buffer(data));
        assert_eq!(overview.points.len(), SAMPLE_OVERVIEW_POINTS);
        for (low, high) in &overview.points {
            assert!(*low < -0.99 && *high > 0.99, "{low} {high}");
        }
    }

    #[test]
    fn silence_is_flat_and_short_samples_fill_every_column() {
        let overview = SampleOverview::of(&buffer(vec![0.0; 10]));
        assert_eq!(overview.points.len(), SAMPLE_OVERVIEW_POINTS);
        assert!(overview.points.iter().all(|p| *p == (0.0, 0.0)));
    }

    #[test]
    fn stereo_is_mixed() {
        let b = SampleBuffer::new(Channels::Stereo, 48_000, vec![1.0, 0.0].into()).unwrap();
        assert!(
            SampleOverview::of(&b)
                .points
                .iter()
                .all(|p| *p == (0.5, 0.5))
        );
    }
}
