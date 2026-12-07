//! Contrato común de los motores de sonido (Sinte y la caja de ritmos, spec 009).

use crate::events::NoteEvent;
use crate::frame::StereoFrame;

/// Lo que el procesador de audio y el plugin saben hacer con un motor.
///
/// Contrato (lo comprueba `tests/instrument_contract.rs`):
/// - todos los métodos son RT: sin reservas, locks, logs ni panics (Principio I);
/// - `render` llena `out` entero con valores finitos dentro de `[-1, 1]`;
/// - con los mismos parámetros, eventos y semilla, el resultado no depende de cómo se parte
///   el render en bloques.
pub trait Instrument: Send {
    /// Instantánea de parámetros que consume el motor.
    type Params;
    /// Aplica una instantánea de parámetros (con suavizado).
    fn set_params(&mut self, params: &Self::Params);
    /// Procesa un evento de nota.
    fn handle_event(&mut self, event: NoteEvent);
    /// Renderiza `out.len()` frames.
    fn render(&mut self, out: &mut [StereoFrame]);
    /// Voces (o pistas) sonando.
    fn active_voices(&self) -> usize;
}
