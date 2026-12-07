//! Cadena de efectos (spec 006, 012): CHORUS → DELAY → REVERB, mezcla envío/retorno
//! (`salida = seco + MIX · húmedo`) y bypass exacto cuando un efecto está apagado y su cola
//! se ha extinguido (FR-505).

use crate::chorus::Chorus;
use crate::constants::PARAM_SMOOTHING_MS;
use crate::delay::StereoDelay;
use crate::frame::SampleRate;
use crate::params::EffectsParams;
use crate::reverb::Reverb;
use crate::smoother::Smoother;

/// Mezcla de un efecto y si está encendido (destino de MIX > 0).
#[derive(Debug, Clone)]
struct Send {
    mix: Smoother,
    on: bool,
}

impl Send {
    fn new(mix: f32, sample_rate: SampleRate) -> Self {
        let mix = unit(mix);
        Self {
            mix: Smoother::new(mix, PARAM_SMOOTHING_MS, sample_rate),
            on: mix > 0.0,
        }
    }

    fn set(&mut self, mix: f32) {
        let mix = unit(mix);
        self.mix.set_target(mix);
        self.on = mix > 0.0;
    }

    /// Ganancia de entrada: con MIX a 0 se corta para que la cola se extinga.
    const fn input_gain(&self) -> f32 {
        if self.on { 1.0 } else { 0.0 }
    }

    /// `true` si la mezcla es o va a ser audible.
    fn audible(&self) -> bool {
        self.on || !self.mix.is_settled() || self.mix.current() > 0.0
    }
}

fn unit(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Chorus, delay y reverb en serie.
#[derive(Debug, Clone)]
pub struct Effects {
    chorus: Chorus,
    delay: StereoDelay,
    delay_send: Send,
    reverb: Reverb,
    reverb_send: Send,
}

impl Effects {
    /// Cadena en silencio (reserva los búferes: llamar antes de arrancar el audio).
    pub fn new(p: &EffectsParams, sample_rate: SampleRate) -> Self {
        Self {
            chorus: Chorus::new(sample_rate, p.chorus),
            delay: StereoDelay::new(sample_rate, p.delay_ms, p.delay_feedback),
            delay_send: Send::new(p.delay_mix, sample_rate),
            reverb: Reverb::new(sample_rate, p.reverb_size, p.reverb_damp),
            reverb_send: Send::new(p.reverb_mix, sample_rate),
        }
    }

    /// Aplica parámetros (destinos de suavizado).
    pub fn set_params(&mut self, p: &EffectsParams) {
        self.chorus.set_mode(p.chorus);
        self.delay.set_time_ms(p.delay_ms);
        self.delay.set_feedback(p.delay_feedback);
        self.delay_send.set(p.delay_mix);
        self.reverb.set_size(p.reverb_size);
        self.reverb.set_damp(p.reverb_damp);
        self.reverb_send.set(p.reverb_mix);
    }

    /// Asienta todos los parámetros (render offline).
    pub fn settle(&mut self) {
        self.chorus.settle();
        self.delay.settle();
        self.reverb.settle();
        self.delay_send.mix.settle();
        self.reverb_send.mix.settle();
    }

    fn delay_running(&self) -> bool {
        self.delay_send.audible() || !self.delay.is_silent()
    }

    fn reverb_running(&self) -> bool {
        self.reverb_send.audible() || !self.reverb.is_silent()
    }

    /// `true` si algún efecto suena o tiene cola: el motor debe seguir renderizando.
    pub fn is_running(&self) -> bool {
        self.chorus.is_running() || self.delay_running() || self.reverb_running()
    }

    /// Procesa un frame. Un efecto apagado y en silencio no se toca (bypass exacto).
    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        let (mut l, mut r) = self.chorus.process(l, r);
        if self.delay_running() {
            let gain = self.delay_send.input_gain();
            let (wet_l, wet_r) = self.delay.process(l * gain, r * gain);
            let mix = self.delay_send.mix.next_sample();
            l += mix * wet_l;
            r += mix * wet_r;
        }
        if self.reverb_running() {
            let gain = self.reverb_send.input_gain();
            let (wet_l, wet_r) = self.reverb.process(l * gain, r * gain);
            let mix = self.reverb_send.mix.next_sample();
            l += mix * wet_l;
            r += mix * wet_r;
        }
        (l, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::OscillatorParams;

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap()
    }

    fn params(delay_mix: f32, reverb_mix: f32) -> EffectsParams {
        EffectsParams {
            delay_mix,
            reverb_mix,
            ..OscillatorParams::default().effects
        }
    }

    #[test]
    fn default_effects_are_an_exact_bypass() {
        let mut fx = Effects::new(&OscillatorParams::default().effects, sr());
        assert!(!fx.is_running());
        for x in [0.3, -0.7, 1e-3, 0.0] {
            assert_eq!(fx.process(x, -x), (x, -x));
        }
    }

    #[test]
    fn tails_keep_running_after_mix_goes_to_zero_then_bypass() {
        let mut fx = Effects::new(&params(0.5, 0.5), sr());
        assert!(fx.is_running());
        fx.process(1.0, 1.0);
        fx.set_params(&params(0.0, 0.0));
        let mut frames = 0;
        while fx.is_running() && frames < 48_000 * 30 {
            fx.process(0.0, 0.0);
            frames += 1;
        }
        assert!(!fx.is_running(), "la cola se extingue");
        assert_eq!(
            fx.process(0.25, 0.5),
            (0.25, 0.5),
            "y vuelve el bypass exacto"
        );
    }

    #[test]
    fn dry_signal_is_never_attenuated() {
        let mut fx = Effects::new(&params(1.0, 1.0), sr());
        // Antes de que llegue el primer eco / la reverb, la salida es la señal seca.
        let (l, r) = fx.process(0.5, 0.5);
        assert!((l - 0.5).abs() < 1e-6 && (r - 0.5).abs() < 1e-6);
    }
}
