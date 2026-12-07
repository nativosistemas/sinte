//! Reloj del secuenciador exacto a la muestra (research R4 y R5).
//!
//! El frame de cada paso se calcula de forma **absoluta** desde un ancla `(frame, paso)`, nunca
//! sumando duraciones: no hay deriva acumulada (SC-901). Un cambio de tempo o de swing re-ancla
//! en el siguiente límite de paso.

use crate::constants::{DRUM_STEPS, MAX_SWING, MAX_TEMPO_BPM, MIN_SWING, MIN_TEMPO_BPM};
use crate::frame::SampleRate;

/// Semicorcheas por negra.
const STEPS_PER_BEAT: f64 = 4.0;

/// Frames que dura una semicorchea a `bpm` y `sample_rate`.
pub fn frames_per_step(bpm: f32, sample_rate: SampleRate) -> f64 {
    let bpm = f64::from(bpm.clamp(MIN_TEMPO_BPM, MAX_TEMPO_BPM));
    sample_rate.as_f64() * 60.0 / (bpm * STEPS_PER_BEAT)
}

/// Retraso de swing (en pasos) de la semicorchea `step` (0-based): las de índice impar, que
/// son las pares de la numeración 1–16, se retrasan `(swing − 0,5) · 2` pasos.
pub fn swing_offset_steps(step: u64, swing: f32) -> f64 {
    if step % 2 == 1 {
        (f64::from(swing.clamp(MIN_SWING, MAX_SWING)) - 0.5) * 2.0
    } else {
        0.0
    }
}

/// Frames (redondeo al par más cercano) que hay desde el ancla hasta un instante situado
/// `steps` pasos después. Único cast auditado del reloj (Principio II).
pub fn frames_until(steps: f64, frames_per_step: f64) -> u64 {
    let frames = (steps * frames_per_step).round_ties_even();
    if !frames.is_finite() || frames <= 0.0 {
        return 0;
    }
    // `frames` es finito y positivo; por encima de 2⁶⁴ satura (nunca ocurre: 10 min ≈ 2²⁵).
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = frames as u64;
    frames
}

/// Reloj propio de la caja (app suelta, render y plugin sin transporte del anfitrión).
#[derive(Debug, Clone, Copy)]
pub struct Clock {
    sample_rate: SampleRate,
    running: bool,
    /// Frame actual desde PLAY.
    frame: u64,
    /// Ancla: frame del paso `anchor_step` sin swing.
    anchor_frame: u64,
    anchor_step: u64,
    frames_per_step: f64,
    swing: f32,
    /// Tempo y swing que entran en el siguiente límite de paso.
    pending_tempo: f32,
    pending_swing: f32,
    /// Próximo paso absoluto y su frame.
    next_step: u64,
    next_frame: u64,
}

impl Clock {
    /// Reloj parado.
    pub fn new(sample_rate: SampleRate, bpm: f32, swing: f32) -> Self {
        Self {
            sample_rate,
            running: false,
            frame: 0,
            anchor_frame: 0,
            anchor_step: 0,
            frames_per_step: frames_per_step(bpm, sample_rate),
            swing,
            pending_tempo: bpm,
            pending_swing: swing,
            next_step: 0,
            next_frame: 0,
        }
    }

    /// `true` mientras corre.
    pub const fn is_running(&self) -> bool {
        self.running
    }

    /// Arranca: el paso 0 suena en el frame siguiente a esta llamada (FR-914).
    pub fn start(&mut self) {
        self.frames_per_step = frames_per_step(self.pending_tempo, self.sample_rate);
        self.swing = self.pending_swing;
        self.running = true;
        self.frame = 0;
        self.anchor_frame = 0;
        self.anchor_step = 0;
        self.next_step = 0;
        self.next_frame = 0;
    }

    /// Para: no se disparan más pasos.
    pub fn stop(&mut self) {
        self.running = false;
    }

    /// Fija el tempo y el swing; entran en el siguiente límite de paso.
    pub fn set_tempo_swing(&mut self, bpm: f32, swing: f32) {
        self.pending_tempo = bpm;
        self.pending_swing = swing;
    }

    /// Frame (desde PLAY) del paso absoluto `step` con el tempo y el swing actuales.
    fn frame_of(&self, step: u64) -> u64 {
        // `step ≥ anchor_step` siempre (los pasos solo avanzan).
        #[allow(clippy::cast_precision_loss)]
        let steps = (step - self.anchor_step) as f64 + swing_offset_steps(step, self.swing);
        self.anchor_frame + frames_until(steps, self.frames_per_step)
    }

    /// `true` si el tempo o el swing pendientes difieren de los actuales.
    fn has_pending_change(&self) -> bool {
        let tempo = frames_per_step(self.pending_tempo, self.sample_rate);
        tempo.to_bits() != self.frames_per_step.to_bits()
            || self.pending_swing.to_bits() != self.swing.to_bits()
    }

    /// Re-ancla en el paso `step` (sin swing) con el tempo y el swing pendientes.
    fn reanchor(&mut self, step: u64) {
        #[allow(clippy::cast_precision_loss)]
        let steps = (step - self.anchor_step) as f64;
        let unswung = self.anchor_frame + frames_until(steps, self.frames_per_step);
        self.anchor_frame = unswung;
        self.anchor_step = step;
        self.frames_per_step = frames_per_step(self.pending_tempo, self.sample_rate);
        self.swing = self.pending_swing;
    }

    /// Avanza un frame. Devuelve el paso absoluto que empieza en este frame, si hay (RT).
    pub fn tick(&mut self) -> Option<u64> {
        if !self.running {
            return None;
        }
        let fired = (self.frame == self.next_frame).then_some(self.next_step);
        if let Some(step) = fired {
            let next = step + 1;
            // Tempo y swing nuevos se aplican a partir del paso siguiente (casos límite). Solo
            // se re-ancla si cambian: re-anclar redondea, y hacerlo en cada paso acumularía error.
            if self.has_pending_change() {
                self.reanchor(step);
            }
            self.next_step = next;
            self.next_frame = self.frame_of(next).max(self.frame + 1);
        }
        self.frame += 1;
        fired
    }
}

/// Transporte del anfitrión (plugin), ya saneado (research R5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostTransport {
    /// Tempo en BPM (40–300).
    pub tempo_bpm: f64,
    /// Posición al inicio del bloque, en negras.
    pub position_beats: f64,
    /// Inicio del compás en curso, en negras.
    pub bar_start_beats: f64,
    /// `true` si el anfitrión está reproduciendo.
    pub playing: bool,
}

impl HostTransport {
    /// Sanea los valores crudos del anfitrión: tempo o posición no finitos, o tempo ≤ 0, dan
    /// `None` (la caja usa entonces su reloj propio); el tempo se satura a 40–300 BPM.
    pub fn new(
        tempo_bpm: f64,
        position_beats: f64,
        bar_start_beats: f64,
        playing: bool,
    ) -> Option<Self> {
        if !(tempo_bpm.is_finite() && tempo_bpm > 0.0 && position_beats.is_finite()) {
            return None;
        }
        let bar_start_beats = if bar_start_beats.is_finite() {
            bar_start_beats
        } else {
            (position_beats / 4.0).floor() * 4.0
        };
        Some(Self {
            tempo_bpm: tempo_bpm.clamp(f64::from(MIN_TEMPO_BPM), f64::from(MAX_TEMPO_BPM)),
            position_beats,
            bar_start_beats,
            playing,
        })
    }
}

/// Frames (hacia arriba) hasta un instante situado `beats` negras más adelante. Segundo cast
/// auditado del reloj: el primer frame cuya posición alcanza el objetivo.
pub fn frames_until_ceil(beats: f64, frames_per_beat: f64) -> u64 {
    let frames = (beats * frames_per_beat - 1e-9).ceil();
    if !frames.is_finite() || frames <= 0.0 {
        return 0;
    }
    // Finito y positivo; el bloque es corto, así que nunca se acerca a 2⁶⁴.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = frames as u64;
    frames
}

/// Posición (negras) del paso absoluto `step` con swing.
fn step_beats(step: i64, swing: f32) -> f64 {
    let offset = swing_offset_steps(step.unsigned_abs(), swing);
    #[allow(clippy::cast_precision_loss)]
    let step = step as f64;
    (step + offset) / STEPS_PER_BEAT
}

/// Reloj que sigue al transporte del anfitrión, bloque a bloque.
#[derive(Debug, Clone, Copy)]
pub struct HostClock {
    sample_rate: SampleRate,
    transport: Option<HostTransport>,
    swing: f32,
    frames_per_beat: f64,
    /// Frame dentro del bloque actual.
    frame: u64,
    /// Próximo paso absoluto y su frame dentro del bloque.
    next_step: Option<i64>,
    next_frame: Option<u64>,
    /// Posición prevista al inicio del bloque siguiente (para detectar saltos).
    expected: Option<f64>,
}

impl HostClock {
    /// Reloj parado.
    pub const fn new(sample_rate: SampleRate) -> Self {
        Self {
            sample_rate,
            transport: None,
            swing: 0.5,
            frames_per_beat: 1.0,
            frame: 0,
            next_step: None,
            next_frame: None,
            expected: None,
        }
    }

    /// `true` si el anfitrión está reproduciendo.
    pub fn is_running(&self) -> bool {
        self.transport.is_some_and(|t| t.playing)
    }

    /// Primer paso cuyo instante es `≥ position` (re-sincronización).
    fn first_step_from(position: f64, swing: f32) -> i64 {
        #[allow(clippy::cast_possible_truncation)]
        let mut step = (position * STEPS_PER_BEAT).floor() as i64 - 1;
        while step_beats(step, swing) < position - 1e-9 {
            step += 1;
        }
        step
    }

    fn schedule(&mut self) {
        self.next_frame = match (self.transport, self.next_step) {
            (Some(t), Some(step)) => {
                let beats = step_beats(step, self.swing) - t.position_beats;
                Some(frames_until_ceil(beats, self.frames_per_beat))
            }
            _ => None,
        };
    }

    /// Empieza un bloque (o tramo) con el transporte del anfitrión y el swing actual.
    pub fn begin_block(&mut self, transport: HostTransport, swing: f32) {
        if let Some(t) = self.transport.filter(|t| t.playing) {
            #[allow(clippy::cast_precision_loss)]
            let advanced = self.frame as f64 / self.frames_per_beat;
            self.expected = Some(t.position_beats + advanced);
        }
        let frames_per_beat = self.sample_rate.as_f64() * 60.0 / transport.tempo_bpm;
        if !transport.playing {
            *self = Self {
                transport: Some(transport),
                ..Self::new(self.sample_rate)
            };
            return;
        }
        let jumped = self.expected.is_none_or(|expected| {
            ((expected - transport.position_beats) * frames_per_beat).abs() > 1.0
        });
        if jumped || self.next_step.is_none() || swing.to_bits() != self.swing.to_bits() {
            self.next_step = Some(Self::first_step_from(transport.position_beats, swing));
        }
        self.transport = Some(transport);
        self.swing = swing;
        self.frames_per_beat = frames_per_beat;
        self.frame = 0;
        self.schedule();
    }

    /// Avanza un frame; devuelve el paso dentro del compás (`0..16`) que empieza en él (RT).
    pub fn tick(&mut self) -> Option<usize> {
        let fired = (self.next_frame == Some(self.frame))
            .then_some(self.next_step)
            .flatten()
            .zip(self.transport);
        if fired.is_some() {
            self.next_step = self.next_step.map(|s| s + 1);
            self.schedule();
            // Nunca dos pasos en el mismo frame.
            if self.next_frame.is_some_and(|f| f <= self.frame) {
                self.next_frame = Some(self.frame + 1);
            }
        }
        self.frame += 1;
        fired.map(|(step, t)| {
            #[allow(clippy::cast_possible_truncation)]
            let bar = (t.bar_start_beats * STEPS_PER_BEAT).round() as i64;
            let steps = i64::try_from(DRUM_STEPS).unwrap_or(16);
            usize::try_from((step - bar).rem_euclid(steps)).unwrap_or(0)
        })
    }
}

/// Paso dentro del compás (`0..16`) de un paso absoluto.
pub fn step_in_bar(step: u64) -> usize {
    let steps = u64::try_from(DRUM_STEPS).unwrap_or(16);
    usize::try_from(step % steps).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sr(hz: u32) -> SampleRate {
        SampleRate::for_render(hz).unwrap_or_else(|_| unreachable!())
    }

    /// Frames en los que dispara el reloj durante `frames` frames.
    fn fire_frames(clock: &mut Clock, frames: u64) -> Vec<(u64, u64)> {
        (0..frames)
            .filter_map(|f| clock.tick().map(|step| (step, f)))
            .collect()
    }

    #[test]
    fn steps_at_120_bpm_48k_are_6000_frames_apart() {
        let mut clock = Clock::new(sr(48_000), 120.0, 0.5);
        clock.start();
        for (step, frame) in fire_frames(&mut clock, 6_000 * 64) {
            assert_eq!(frame, step * 6_000);
        }
    }

    #[test]
    fn no_drift_at_awkward_tempos() {
        let mut clock = Clock::new(sr(44_100), 133.0, 0.5);
        clock.start();
        let f = frames_per_step(133.0, sr(44_100));
        let fired = fire_frames(&mut clock, 44_100 * 600);
        assert!(fired.len() > 5_000);
        for (step, frame) in fired {
            #[allow(clippy::cast_precision_loss)]
            let expected = (step as f64 * f).round_ties_even();
            #[allow(clippy::cast_precision_loss)]
            let frame = frame as f64;
            assert!((frame - expected).abs() < 0.5, "paso {step}");
        }
    }

    #[test]
    fn tempo_change_applies_from_the_next_step() {
        let mut clock = Clock::new(sr(48_000), 120.0, 0.5);
        clock.start();
        let first = fire_frames(&mut clock, 6_001);
        assert_eq!(first, vec![(0, 0), (1, 6_000)]);
        clock.set_tempo_swing(60.0, 0.5);
        // El paso 2 ya estaba calculado (12 000); desde ahí, 12 000 frames por paso.
        let rest = fire_frames(&mut clock, 30_000);
        assert_eq!(rest.first(), Some(&(2, 5_999)));
        assert_eq!(rest.get(1), Some(&(3, 17_999)));
    }

    #[test]
    fn start_fires_step_zero_on_the_next_frame_and_stop_silences() {
        let mut clock = Clock::new(sr(48_000), 120.0, 0.5);
        assert_eq!(clock.tick(), None);
        clock.start();
        assert_eq!(clock.tick(), Some(0));
        clock.stop();
        assert_eq!(fire_frames(&mut clock, 20_000), Vec::new());
    }

    #[test]
    fn swing_delays_odd_steps_only() {
        for swing in [0.5_f32, 0.66, 0.75] {
            let mut clock = Clock::new(sr(48_000), 120.0, swing);
            clock.start();
            for (step, frame) in fire_frames(&mut clock, 6_000 * 64) {
                let expected =
                    step * 6_000 + frames_until(swing_offset_steps(step, swing), 6_000.0);
                assert_eq!(frame, expected, "swing {swing}, paso {step}");
            }
        }
    }

    #[test]
    fn extreme_swing_and_tempo_keep_every_step_in_order() {
        let mut clock = Clock::new(sr(44_100), 300.0, 0.75);
        clock.start();
        let fired = fire_frames(&mut clock, 44_100 * 10);
        for (i, (step, _)) in fired.iter().enumerate() {
            assert_eq!(*step, u64::try_from(i).unwrap_or(0));
        }
        assert!(fired.windows(2).all(|w| w[0].1 < w[1].1));
    }

    #[test]
    fn step_in_bar_wraps() {
        assert_eq!(step_in_bar(0), 0);
        assert_eq!(step_in_bar(17), 1);
    }

    fn host(tempo: f64, position: f64, bar: f64) -> HostTransport {
        HostTransport::new(tempo, position, bar, true).unwrap_or_else(|| unreachable!())
    }

    /// Frames de los pasos (en el compás) de un bloque de `frames` frames.
    fn host_block(
        clock: &mut HostClock,
        t: HostTransport,
        swing: f32,
        frames: u64,
    ) -> Vec<(usize, u64)> {
        clock.begin_block(t, swing);
        (0..frames)
            .filter_map(|f| clock.tick().map(|s| (s, f)))
            .collect()
    }

    #[test]
    fn host_transport_is_sanitized() {
        assert!(HostTransport::new(f64::NAN, 0.0, 0.0, true).is_none());
        assert!(HostTransport::new(0.0, 0.0, 0.0, true).is_none());
        assert!(HostTransport::new(120.0, f64::INFINITY, 0.0, true).is_none());
        let t = HostTransport::new(999.0, 1.0, f64::NAN, true).unwrap_or_else(|| unreachable!());
        assert!((t.tempo_bpm - 300.0).abs() < 1e-9 && t.bar_start_beats.abs() < 1e-9);
    }

    #[test]
    fn host_steps_land_on_the_beat_grid() {
        // 95 BPM, compás 3 (negra 8): el paso 1 del compás cae en el frame 0.
        let mut clock = HostClock::new(sr(48_000));
        let fpb = 48_000.0 * 60.0 / 95.0;
        let mut position = 8.0;
        let mut fired = Vec::new();
        for block in 0..200u64 {
            let t = host(95.0, position, (position / 4.0).floor() * 4.0);
            for (step, f) in host_block(&mut clock, t, 0.5, 512) {
                fired.push((step, block * 512 + f));
            }
            position += 512.0 / fpb;
        }
        assert_eq!(fired.first(), Some(&(0, 0)));
        for (i, (step, frame)) in fired.iter().enumerate() {
            assert_eq!(*step, i % 16);
            #[allow(clippy::cast_precision_loss)]
            let expected = frames_until_ceil(i as f64 / 4.0, fpb);
            assert_eq!(*frame, expected, "paso {i}");
        }
    }

    #[test]
    fn host_tempo_change_and_jump_back_resync_without_duplicates() {
        let mut clock = HostClock::new(sr(48_000));
        // 120 BPM: 24 000 frames por negra; bloque que cubre el paso 0 y el 1.
        let first = host_block(&mut clock, host(120.0, 0.0, 0.0), 0.5, 6_001);
        assert_eq!(first, vec![(0, 0), (1, 6_000)]);
        // Cambio de tempo a 60 BPM justo después: el paso 2 cae a 0,5 negras.
        let pos = 6_001.0 / 24_000.0;
        let second = host_block(&mut clock, host(60.0, pos, 0.0), 0.5, 48_000);
        let fpb = 48_000.0;
        assert_eq!(
            second.first(),
            Some(&(2, frames_until_ceil(0.5 - pos, fpb)))
        );
        // Salto atrás al inicio del bucle: vuelve al paso 0 sin repetir el de llegada.
        let back = host_block(&mut clock, host(60.0, 0.0, 0.0), 0.5, 100);
        assert_eq!(back, vec![(0, 0)]);
    }

    #[test]
    fn host_stopped_fires_nothing_and_swing_follows_the_grid() {
        let mut clock = HostClock::new(sr(48_000));
        let stopped = HostTransport::new(120.0, 0.0, 0.0, false).unwrap_or_else(|| unreachable!());
        assert_eq!(host_block(&mut clock, stopped, 0.5, 48_000), Vec::new());
        let swung = host_block(&mut clock, host(120.0, 0.0, 0.0), 0.75, 12_001);
        assert_eq!(swung, vec![(0, 0), (1, 9_000), (2, 12_000)]);
    }
}
