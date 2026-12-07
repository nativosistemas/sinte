//! Procesador de audio independiente del dispositivo. Es lo único que se ejecuta en el
//! callback de tiempo real: sin reservas, sin locks, sin logs, sin panics (Principio I).

use crate::channel_map::{write_frame, write_silence};
use cpal::FromSample;
use sinte_core::{Engine, EventConsumer, Instrument, ParamSource, StereoFrame};
use std::sync::Arc;

/// Frames procesados por bloque interno (búfer en pila, fijado en `plan.md`).
pub const PROCESS_BLOCK_FRAMES: usize = 64;

/// Une motor, fuente de parámetros y colas de eventos.
pub struct AudioProcessor<P, I = Engine>
where
    I: Instrument,
    P: ParamSource<Snapshot = I::Params>,
{
    engine: I,
    params: Arc<P>,
    consumers: Vec<EventConsumer>,
    block: [StereoFrame; PROCESS_BLOCK_FRAMES],
    /// Pico `|muestra|` por canal desde la última llamada a [`AudioProcessor::take_peak`].
    peak: StereoFrame,
}

impl<P, I> std::fmt::Debug for AudioProcessor<P, I>
where
    I: Instrument,
    P: ParamSource<Snapshot = I::Params>,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioProcessor")
            .field("consumers", &self.consumers.len())
            .finish_non_exhaustive()
    }
}

impl<P, I> AudioProcessor<P, I>
where
    I: Instrument,
    P: ParamSource<Snapshot = I::Params>,
{
    /// Crea el procesador. Todas las reservas ocurren aquí, antes de arrancar el stream.
    pub fn new(engine: I, params: Arc<P>, consumers: Vec<EventConsumer>) -> Self {
        Self {
            engine,
            params,
            consumers,
            block: [StereoFrame::SILENCE; PROCESS_BLOCK_FRAMES],
            peak: StereoFrame::SILENCE,
        }
    }

    /// Rellena el búfer entrelazado del dispositivo (RT-safe).
    ///
    /// Lee una instantánea de parámetros, drena las colas de eventos y renderiza en bloques
    /// de [`PROCESS_BLOCK_FRAMES`]. Si `channels == 0` o sobran muestras sueltas, se escribe silencio.
    pub fn process<T: FromSample<f32>>(&mut self, out: &mut [T], channels: usize) {
        if channels == 0 {
            write_silence(out);
            return;
        }
        self.engine.set_params(&self.params.snapshot());
        self.drain_events();

        let mut chunks = out.chunks_exact_mut(channels * PROCESS_BLOCK_FRAMES);
        for chunk in &mut chunks {
            self.render_chunk(chunk, channels);
        }
        let tail = chunks.into_remainder();
        self.render_chunk(tail, channels);
    }

    fn drain_events(&mut self) {
        for consumer in &mut self.consumers {
            while let Some(event) = consumer.pop() {
                self.engine.handle_event(event);
            }
        }
    }

    fn render_chunk<T: FromSample<f32>>(&mut self, chunk: &mut [T], channels: usize) {
        let frames = (chunk.len() / channels).min(PROCESS_BLOCK_FRAMES);
        let Some(block) = self.block.get_mut(..frames) else {
            return;
        };
        self.engine.render(block);
        for frame in block.iter() {
            self.peak.l = self.peak.l.max(frame.l.abs());
            self.peak.r = self.peak.r.max(frame.r.abs());
        }
        let mut device_frames = chunk.chunks_exact_mut(channels);
        for (dst, frame) in (&mut device_frames).zip(block.iter()) {
            write_frame(dst, *frame);
        }
        write_silence(device_frames.into_remainder());
    }

    /// Pico de salida por canal desde la última llamada; lo reinicia (RT-safe).
    pub fn take_peak(&mut self) -> StereoFrame {
        std::mem::replace(&mut self.peak, StereoFrame::SILENCE)
    }

    /// Acceso al motor (tests y diagnóstico).
    pub fn engine(&self) -> &I {
        &self.engine
    }
}
