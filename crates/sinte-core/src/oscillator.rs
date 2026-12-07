//! Oscilador estéreo: dos acumuladores Q0.32 (L/R) para permitir desafinación estéreo, más
//! el sub-oscilador (spec 012): una cuadrada a la mitad de la frecuencia de cada canal.

use crate::frame::StereoFrame;
use crate::noise::Noise;
use crate::phase::{Phase, increment_to_unit};
use crate::waveform::{Pulse, Shape};

/// Cuadrada del sub-oscilador.
const SUB_SQUARE: Pulse = Pulse { duty: 0.5 };

/// Oscilador con fase independiente por canal.
#[derive(Debug, Clone, Default)]
pub struct Oscillator {
    phase_l: Phase,
    phase_r: Phase,
    inc_l: u32,
    inc_r: u32,
    dt_l: f32,
    dt_r: f32,
    sub_l: Phase,
    sub_r: Phase,
}

/// Salida de un paso del oscilador: forma de onda principal y sub-oscilador.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OscOutput {
    /// Forma de onda principal.
    pub main: StereoFrame,
    /// Sub-oscilador (cuadrada una octava abajo).
    pub sub: StereoFrame,
}

impl Oscillator {
    /// Fija los incrementos de fase por muestra de cada canal.
    pub fn set_increments(&mut self, inc_l: u32, inc_r: u32) {
        self.inc_l = inc_l;
        self.inc_r = inc_r;
        self.dt_l = increment_to_unit(inc_l);
        self.dt_r = increment_to_unit(inc_r);
    }

    /// Reinicia ambas fases a `start` (inicio de nota desde silencio).
    pub fn reset(&mut self, start: u32) {
        self.phase_l = Phase(start);
        self.phase_r = Phase(start);
        self.sub_l = Phase(0);
        self.sub_r = Phase(0);
    }

    /// Genera un frame leyendo con los desfases dados y avanza las fases.
    pub fn next(
        &mut self,
        shape: &dyn Shape,
        offset_l: u32,
        offset_r: u32,
        noise: &mut Noise,
    ) -> StereoFrame {
        let t_l = self.phase_l.offset(offset_l).to_unit();
        let t_r = self.phase_r.offset(offset_r).to_unit();
        let frame = StereoFrame::new(
            shape.value(t_l, self.dt_l, noise),
            shape.value(t_r, self.dt_r, noise),
        );
        self.phase_l = self.phase_l.advanced(self.inc_l);
        self.phase_r = self.phase_r.advanced(self.inc_r);
        frame
    }

    /// Como [`Oscillator::next`], y además el sub-oscilador si `with_sub` (si no, silencio;
    /// sus fases avanzan igual para que encenderlo no cambie su alineación).
    pub fn next_with_sub(
        &mut self,
        shape: &dyn Shape,
        offset_l: u32,
        offset_r: u32,
        noise: &mut Noise,
        with_sub: bool,
    ) -> OscOutput {
        let sub = if with_sub {
            StereoFrame::new(
                SUB_SQUARE.value(self.sub_l.to_unit(), self.dt_l / 2.0, noise),
                SUB_SQUARE.value(self.sub_r.to_unit(), self.dt_r / 2.0, noise),
            )
        } else {
            StereoFrame::SILENCE
        };
        self.sub_l = self.sub_l.advanced(self.inc_l / 2);
        self.sub_r = self.sub_r.advanced(self.inc_r / 2);
        OscOutput {
            main: self.next(shape, offset_l, offset_r, noise),
            sub,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Waveform;
    use crate::phase::{cycles_to_phase, increment_for};

    #[test]
    fn stereo_phase_offset_shifts_right_channel() {
        let mut osc = Oscillator::default();
        let inc = increment_for(100.0, 48_000.0);
        osc.set_increments(inc, inc);
        let quarter = cycles_to_phase(0.25);
        let f = osc.next(Waveform::Sine.shape(), 0, quarter, &mut Noise::new(1));
        assert!(f.l.abs() < 1e-6);
        assert!((f.r - 1.0).abs() < 1e-6);
    }

    #[test]
    fn sub_runs_one_octave_below() {
        let mut osc = Oscillator::default();
        let inc = increment_for(100.0, 48_000.0);
        osc.set_increments(inc, inc);
        osc.reset(0);
        let mut noise = Noise::new(1);
        let (mut main_rises, mut sub_rises) = (0, 0);
        let mut prev = osc.next_with_sub(Waveform::Square.shape(), 0, 0, &mut noise, true);
        for _ in 0..48_000 {
            let out = osc.next_with_sub(Waveform::Square.shape(), 0, 0, &mut noise, true);
            main_rises += usize::from(prev.main.l < 0.0 && out.main.l >= 0.0);
            sub_rises += usize::from(prev.sub.l < 0.0 && out.sub.l >= 0.0);
            prev = out;
        }
        assert!((99..=101).contains(&main_rises), "{main_rises}");
        assert!((49..=51).contains(&sub_rises), "{sub_rises}");
    }

    #[test]
    fn sub_off_is_silent_and_main_unchanged() {
        let inc = increment_for(220.0, 48_000.0);
        let (mut a, mut b) = (Oscillator::default(), Oscillator::default());
        a.set_increments(inc, inc);
        b.set_increments(inc, inc);
        let (mut na, mut nb) = (Noise::new(1), Noise::new(1));
        for _ in 0..1_000 {
            let out = a.next_with_sub(Waveform::Saw.shape(), 0, 0, &mut na, false);
            assert_eq!(out.sub, StereoFrame::SILENCE);
            assert_eq!(out.main, b.next(Waveform::Saw.shape(), 0, 0, &mut nb));
        }
    }

    #[test]
    fn reset_sets_both_phases() {
        let mut osc = Oscillator::default();
        osc.reset(cycles_to_phase(0.25));
        let f = osc.next(Waveform::Sine.shape(), 0, 0, &mut Noise::new(1));
        assert!((f.l - 1.0).abs() < 1e-6 && (f.r - 1.0).abs() < 1e-6);
    }
}
