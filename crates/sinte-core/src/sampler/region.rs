//! Región de reproducción y bucle (`SampleRegion`), en frames del sample.
//!
//! `SampleRegion::new` corrige los valores incoherentes a la combinación válida más cercana
//! (data-model, «Región de reproducción»; FR-1423, FR-1425), en este orden:
//!
//! 1. `start`/`end` desde las fracciones; si la región mide menos de `MIN_REGION_FRAMES`, se
//!    alarga `end` y, si no cabe, se adelanta `start`.
//! 2. `loop_start`/`loop_end` saturados a `[start, end]`, con la misma corrección de longitud.
//! 3. `xfade = min(CROSSFADE × loop_len, loop_len / 2, loop_start − start)` (research R6).

use super::params::PlaybackParams;
use crate::constants::MIN_REGION_FRAMES;
use crate::phase::fraction_to_frame;

/// Región de reproducción en frames del sample.
///
/// Invariantes (con `frames ≥ 1`): `0 ≤ start < end ≤ frames`, `end − start ≥ min(64, frames)`,
/// `start ≤ loop_start < loop_end ≤ end`, `xfade ≤ (loop_end − loop_start) / 2` y
/// `xfade ≤ loop_start − start`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRegion {
    /// Primer frame que suena.
    pub start: u32,
    /// Frame donde termina (exclusivo).
    pub end: u32,
    /// Inicio del bucle.
    pub loop_start: u32,
    /// Fin del bucle (exclusivo).
    pub loop_end: u32,
    /// Frames del fundido cruzado del bucle.
    pub xfade: u32,
}

/// Corrige `[lo, hi)` dentro de `[floor, ceil]` para que mida al menos `min_len`: primero
/// alarga `hi` y, si no cabe, adelanta `lo`. Requiere `ceil − floor ≥ min_len`.
fn ensure_len(lo: u32, hi: u32, floor: u32, ceil: u32, min_len: u32) -> (u32, u32) {
    if hi >= lo.saturating_add(min_len) {
        return (lo, hi);
    }
    let hi = lo.saturating_add(min_len).min(ceil);
    let lo = lo.min(hi.saturating_sub(min_len)).max(floor);
    (lo, hi)
}

impl SampleRegion {
    /// Todo el sample, sin fundido de bucle.
    pub const fn whole(frames: u32) -> Self {
        Self {
            start: 0,
            end: frames,
            loop_start: 0,
            loop_end: frames,
            xfade: 0,
        }
    }

    /// Región de `playback` sobre un sample de `frames` frames, ya corregida.
    pub fn new(playback: &PlaybackParams, frames: u32) -> Self {
        if frames == 0 {
            return Self::whole(0);
        }
        // 1. START/END. Un sample de menos de 64 frames usa todo el sample.
        let min_len = MIN_REGION_FRAMES.min(frames);
        let start = fraction_to_frame(playback.start, frames);
        let end = fraction_to_frame(playback.end, frames);
        let (start, end) = ensure_len(start, end, 0, frames, min_len);
        // 2. Bucle dentro de la región.
        let loop_min = MIN_REGION_FRAMES.min(end - start);
        let loop_start = fraction_to_frame(playback.loop_start, frames).clamp(start, end);
        let loop_end = fraction_to_frame(playback.loop_end, frames).clamp(start, end);
        let (loop_start, loop_end) = ensure_len(loop_start, loop_end, start, end, loop_min);
        // 3. Fundido cruzado.
        let loop_len = loop_end - loop_start;
        let xfade = fraction_to_frame(playback.crossfade, loop_len)
            .min(loop_len / 2)
            .min(loop_start - start);
        Self {
            start,
            end,
            loop_start,
            loop_end,
            xfade,
        }
    }

    /// Crossfade efectivo, como fracción del loop (`0..=0,5`): lo que de verdad suena tras las
    /// correcciones (research R6, «consecuencia documentada»).
    pub fn crossfade_fraction(&self) -> f64 {
        let len = self.loop_end - self.loop_start;
        if len == 0 {
            0.0
        } else {
            f64::from(self.xfade) / f64::from(len)
        }
    }

    /// Frames de la región.
    pub const fn len(&self) -> u32 {
        self.end - self.start
    }

    /// `true` si la región no tiene frames (solo con un sample vacío).
    pub const fn is_empty(&self) -> bool {
        self.end == self.start
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::MAX_SAMPLE_FRAMES;
    use crate::sampler::params::SamplerParams;
    use proptest::prelude::*;

    fn playback(start: f32, end: f32, loop_start: f32, loop_end: f32, xf: f32) -> PlaybackParams {
        PlaybackParams {
            start,
            end,
            loop_start,
            loop_end,
            crossfade: xf,
            ..SamplerParams::default().playback
        }
    }

    fn region(start: f32, end: f32, frames: u32) -> SampleRegion {
        SampleRegion::new(&playback(start, end, 0.0, 1.0, 0.0), frames)
    }

    /// Comprueba todas las invariantes del data-model.
    fn assert_invariants(r: &SampleRegion, frames: u32) {
        assert!(r.start < r.end && r.end <= frames, "{r:?} / {frames}");
        assert!(r.end - r.start >= MIN_REGION_FRAMES.min(frames), "{r:?}");
        assert!(r.start <= r.loop_start && r.loop_start < r.loop_end && r.loop_end <= r.end);
        assert!(r.xfade <= (r.loop_end - r.loop_start) / 2, "{r:?}");
        assert!(r.xfade <= r.loop_start - r.start, "{r:?}");
    }

    #[test]
    fn fractions_map_to_rounded_frames() {
        let r = region(0.25, 0.5, 1_000);
        assert_eq!((r.start, r.end), (250, 500));
        assert_invariants(&r, 1_000);
        assert_eq!(region(0.0, 1.0, 1_000), SampleRegion::whole(1_000));
    }

    #[test]
    fn start_after_end_is_corrected_to_the_minimum_length() {
        let r = region(0.6, 0.3, 1_000);
        assert_eq!((r.start, r.end), (600, 664));
        assert_invariants(&r, 1_000);
        // Sin sitio detrás: START retrocede.
        let r = region(1.0, 1.0, 1_000);
        assert_eq!((r.start, r.end), (936, 1_000));
        assert_invariants(&r, 1_000);
    }

    #[test]
    fn short_samples_use_the_whole_sample() {
        for frames in [1, 2, 10, 63, 64] {
            let r = region(0.5, 0.5, frames);
            assert_eq!((r.start, r.end), (0, frames));
            assert_invariants(&r, frames);
        }
    }

    #[test]
    fn the_loop_is_clamped_inside_the_region() {
        let r = SampleRegion::new(&playback(0.2, 0.8, 0.0, 1.0, 0.0), 1_000);
        assert_eq!((r.loop_start, r.loop_end), (200, 800));
        let r = SampleRegion::new(&playback(0.2, 0.8, 0.5, 0.5, 0.0), 1_000);
        assert_eq!((r.loop_start, r.loop_end), (500, 564));
        let r = SampleRegion::new(&playback(0.2, 0.8, 0.9, 0.9, 0.0), 1_000);
        assert_eq!((r.loop_start, r.loop_end), (736, 800));
        assert_invariants(&r, 1_000);
    }

    #[test]
    fn crossfade_is_limited_by_half_the_loop_and_the_lead_in() {
        // 10 % de un bucle de 400 frames.
        let r = SampleRegion::new(&playback(0.0, 1.0, 0.5, 0.9, 0.1), 1_000);
        assert_eq!(r.xfade, 40);
        // Como mucho la mitad del bucle.
        let r = SampleRegion::new(&playback(0.0, 1.0, 0.5, 0.9, 1.0), 1_000);
        assert_eq!(r.xfade, 200);
        // Y como mucho lo que hay antes del bucle.
        let r = SampleRegion::new(&playback(0.0, 1.0, 0.03, 0.9, 1.0), 1_000);
        assert_eq!(r.xfade, 30);
        let r = SampleRegion::new(&playback(0.0, 1.0, 0.0, 1.0, 0.5), 1_000);
        assert_eq!(r.xfade, 0);
    }

    #[test]
    fn effective_crossfade_is_reported_as_a_fraction_of_the_loop() {
        let r = SampleRegion::new(&playback(0.0, 1.0, 0.5, 0.9, 0.1), 1_000);
        assert!((r.crossfade_fraction() - 0.1).abs() < 1e-9);
        let r = SampleRegion::new(&playback(0.0, 1.0, 0.03, 0.9, 1.0), 1_000);
        assert!((r.crossfade_fraction() - 30.0 / 870.0).abs() < 1e-9);
        assert!(SampleRegion::whole(0).crossfade_fraction().abs() < 1e-12);
    }

    fn fraction() -> impl Strategy<Value = f32> {
        prop_oneof![
            4 => -0.5f32..1.5,
            1 => Just(f32::NAN),
            1 => Just(f32::INFINITY),
            1 => Just(f32::NEG_INFINITY),
            1 => Just(0.0),
            1 => Just(1.0),
        ]
    }

    proptest! {
        #[test]
        fn invariants_hold_for_any_input(
            start in fraction(),
            end in fraction(),
            loop_start in fraction(),
            loop_end in fraction(),
            xfade in fraction(),
            frames in prop_oneof![1u32..=200, 1u32..=MAX_SAMPLE_FRAMES],
        ) {
            let r = SampleRegion::new(&playback(start, end, loop_start, loop_end, xfade), frames);
            assert_invariants(&r, frames);
        }
    }
}
