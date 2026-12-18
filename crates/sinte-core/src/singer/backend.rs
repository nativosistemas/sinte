//! Contrato entre la articulación y el motor de sonido (research R2). La spec 022 tiene un solo
//! motor, el de formantes; la spec 023 puede sumar un banco de voz grabado.

use super::bank::{EngineChoice, UnitCue};
use super::phones::{Phone, PhonePart};
use crate::frame::SampleRate;

/// Lo que la articulación le pide al motor cada [`SINGER_CONTROL_FRAMES`] frames.
///
/// [`SINGER_CONTROL_FRAMES`]: crate::constants::SINGER_CONTROL_FRAMES
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceFrame {
    /// Fonema (ya realizado según el dialecto) y parte de la que se viene.
    pub from: (Phone, PhonePart),
    /// Fonema y parte hacia la que se va.
    pub to: (Phone, PhonePart),
    /// Avance de la transición de los formantes de `from` a `to` (0..=1).
    pub blend: f32,
    /// Avance de la transición del nivel (voz y ruido) de `from` a `to` (0..=1). Va más rápido
    /// que `blend`: tras una explosión la voz entra de golpe y los formantes siguen moviéndose.
    pub level_blend: f32,
    /// Frecuencia fundamental en Hz, con portamento y vibrato.
    pub f0_hz: f64,
    /// Nivel: envolvente × velocidad (0..=1).
    pub level: f32,
    /// Aire (0..=1).
    pub breath: f32,
    /// Tensión de la glotis, ya con el aporte de la velocidad (0..=1).
    pub tension: f32,
    /// Escala de los formantes (`1 + FORMANT`, 0,5..=1,5).
    pub formant_scale: f32,
    /// Próximas unidades para el motor de banco (spec 023; el de formantes las ignora).
    pub units: [Option<UnitCue>; 2],
    /// Frame absoluto del comienzo del bloque.
    pub now: u64,
    /// Frame del Note Off programado, si se conoce.
    pub release_at: Option<u64>,
    /// Motor elegido con ENGINE.
    pub engine: EngineChoice,
}

impl VoiceFrame {
    /// Silencio con la vocal `/a/` (estado inicial).
    pub const SILENCE: Self = Self {
        from: (Phone::A, PhonePart::Steady),
        to: (Phone::A, PhonePart::Steady),
        blend: 1.0,
        level_blend: 1.0,
        f0_hz: 220.0,
        level: 0.0,
        breath: 0.0,
        tension: 0.5,
        formant_scale: 1.0,
        units: [None, None],
        now: 0,
        release_at: None,
        engine: EngineChoice::Formant,
    };
}

/// Motor de sonido de la voz: convierte cada [`VoiceFrame`] en audio mono.
///
/// Contrato: `new` reserva todo; `reset` y `render` no reservan, no toman locks y no tienen
/// caminos de panic (Principio I); `render` da valores finitos; con la misma semilla y los
/// mismos frames, la misma salida.
pub trait VoiceBackend: Send {
    /// Crea el motor.
    fn new(sample_rate: SampleRate) -> Self
    where
        Self: Sized;
    /// Vuelve al silencio y fija la semilla del ruido.
    fn reset(&mut self, seed: u64);
    /// Llena `out` (mono) siguiendo `frame`. `out.len() ≤ SINGER_CONTROL_FRAMES`.
    fn render(&mut self, frame: &VoiceFrame, out: &mut [f32]);
    /// Olvida lo que tenía programado (la agenda de la voz se vació). Por defecto, nada.
    fn cancel_pending(&mut self) {}
    /// `true` si el motor canta con un banco (la articulación adelanta los ataques). Por defecto, no.
    fn has_bank(&self) -> bool {
        false
    }
}
