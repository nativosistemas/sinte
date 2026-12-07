//! Transporte del estudio exacto a la muestra (plan «Tick → frame»): la posición de cada frame se
//! calcula desde un ancla `(frame, negras)`, nunca sumando duraciones, así que no hay deriva.
//! Cambiar el tempo o ir a otra posición re-ancla en el frame actual. RT: sin reservas.

use super::time::{frames_per_beat, ticks_at, ticks_per_beat_f64};
use crate::drums::sequencer::frames_until_ceil;
use crate::frame::SampleRate;

/// Reloj del transporte.
#[derive(Debug, Clone, Copy)]
pub struct Transport {
    sample_rate: SampleRate,
    playing: bool,
    /// Frames transcurridos desde el último ancla.
    elapsed: u64,
    /// Posición del ancla, en negras.
    anchor_beats: f64,
    frames_per_beat: f64,
    bpm: f32,
}

/// Negras de una posición en ticks.
fn beats_of(tick: u64) -> f64 {
    // Una canción no pasa de 2²¹ ticks: conversión exacta.
    #[allow(clippy::cast_precision_loss)]
    let tick = tick as f64;
    tick / ticks_per_beat_f64()
}

impl Transport {
    /// Transporte parado en la posición 0.
    pub fn new(sample_rate: SampleRate, bpm: f32) -> Self {
        Self {
            sample_rate,
            playing: false,
            elapsed: 0,
            anchor_beats: 0.0,
            frames_per_beat: frames_per_beat(bpm, sample_rate),
            bpm,
        }
    }

    /// `true` mientras corre.
    pub const fn is_playing(&self) -> bool {
        self.playing
    }

    /// Tempo actual (BPM, sin saturar).
    pub const fn bpm(&self) -> f32 {
        self.bpm
    }

    /// Frames por negra con el tempo actual.
    pub const fn frames_per_beat(&self) -> f64 {
        self.frames_per_beat
    }

    /// Posición actual, en negras.
    pub fn beats(&self) -> f64 {
        // Frames de una canción (≤ 2³⁸ a 96 kHz y 40 BPM): sin pérdida apreciable.
        #[allow(clippy::cast_precision_loss)]
        let elapsed = self.elapsed as f64;
        self.anchor_beats + elapsed / self.frames_per_beat
    }

    /// Posición actual, en ticks (hacia abajo).
    pub fn tick(&self) -> u64 {
        ticks_at(self.beats() * ticks_per_beat_f64(), 1.0)
    }

    /// Ancla en `tick` en el frame actual (ir a una posición).
    pub fn locate(&mut self, tick: u64) {
        self.anchor_beats = beats_of(tick);
        self.elapsed = 0;
    }

    /// Arranca en `tick`: esa posición suena en el primer frame.
    pub fn start(&mut self, tick: u64) {
        self.locate(tick);
        self.playing = true;
    }

    /// Para; la posición se conserva.
    pub fn stop(&mut self) {
        self.anchor_beats = self.beats();
        self.elapsed = 0;
        self.playing = false;
    }

    /// Cambia el tempo; si cambia, re-ancla en el frame actual (la posición musical se conserva).
    pub fn set_tempo(&mut self, bpm: f32) {
        if bpm.to_bits() == self.bpm.to_bits() {
            return;
        }
        self.anchor_beats = self.beats();
        self.elapsed = 0;
        self.bpm = bpm;
        self.frames_per_beat = frames_per_beat(bpm, self.sample_rate);
    }

    /// Frames desde el frame actual hasta el primero cuya posición alcanza `tick` (0 si ya pasó).
    pub fn frames_until(&self, tick: u64) -> u64 {
        let beats = beats_of(tick) - self.anchor_beats;
        frames_until_ceil(beats, self.frames_per_beat).saturating_sub(self.elapsed)
    }

    /// Avanza `frames` frames si corre.
    pub fn advance(&mut self, frames: u64) {
        if self.playing {
            self.elapsed = self.elapsed.saturating_add(frames);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap_or_else(|_| unreachable!())
    }

    #[test]
    fn events_fall_on_their_exact_frame() {
        let mut t = Transport::new(sr(), 120.0);
        t.start(0);
        assert_eq!(t.frames_until(0), 0);
        assert_eq!(t.frames_until(960), 24_000);
        assert_eq!(t.frames_until(1), 25);
        t.advance(24_000);
        assert_eq!(t.tick(), 960);
        assert_eq!(t.frames_until(960), 0);
        assert_eq!(t.frames_until(0), 0, "lo pasado es 0");
    }

    #[test]
    fn no_drift_after_ten_minutes() {
        let mut t = Transport::new(sr(), 120.0);
        t.start(0);
        for _ in 0..(10 * 60 * 48_000 / 64) {
            t.advance(64);
        }
        assert_eq!(t.tick(), 10 * 60 * 2 * 960);
        assert_eq!(t.frames_until(10 * 60 * 2 * 960 + 960), 24_000);
    }

    #[test]
    fn tempo_change_keeps_the_musical_position() {
        let mut t = Transport::new(sr(), 120.0);
        t.start(0);
        t.advance(24_000);
        t.set_tempo(60.0);
        assert_eq!(t.tick(), 960);
        assert_eq!(t.frames_until(1_920), 48_000);
    }

    #[test]
    fn stop_and_locate() {
        let mut t = Transport::new(sr(), 120.0);
        t.advance(1_000);
        assert_eq!(t.tick(), 0, "parado no avanza");
        t.start(3_840);
        t.advance(12_000);
        t.stop();
        assert!(!t.is_playing());
        assert_eq!(t.tick(), 3_840 + 480);
        t.locate(0);
        assert_eq!(t.tick(), 0);
    }

    #[test]
    fn odd_tempos_still_land_on_the_first_frame_at_or_after_the_tick() {
        let mut t = Transport::new(sr(), 97.0);
        t.start(0);
        let fpb = t.frames_per_beat();
        for tick in [1_u64, 333, 960, 12_345] {
            let frames = t.frames_until(tick);
            #[allow(clippy::cast_precision_loss)]
            let (before, at) = ((frames - 1) as f64 / fpb, frames as f64 / fpb);
            #[allow(clippy::cast_precision_loss)]
            let target = tick as f64 / 960.0;
            assert!(before < target && at >= target - 1e-9, "{tick}");
        }
    }
}
