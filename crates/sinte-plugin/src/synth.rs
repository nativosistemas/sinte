//! Motor más búfer de bloque: renderiza a los canales separados (no entrelazados) que
//! entrega un DAW. Independiente del formato de plugin y testeable offline. Todo es RT-safe
//! (Principio I): sin reservas, sin locks, sin logs y sin caminos de panic.

use sinte_core::{Engine, Instrument, NoteEvent, SampleRate, StereoFrame};

/// Frames procesados por bloque interno (búfer en pila).
pub const BLOCK_FRAMES: usize = 64;

/// Instrumento (Sinte o la caja de ritmos) listo para un anfitrión.
#[derive(Debug)]
pub struct Synth<I: Instrument = Engine> {
    engine: I,
    block: [StereoFrame; BLOCK_FRAMES],
    /// Pico `|muestra|` por canal desde la última llamada a [`Synth::take_peak`].
    peak: StereoFrame,
}

impl Synth {
    /// Crea el sintetizador. Todas las reservas del motor ocurren aquí.
    pub fn new(sample_rate: SampleRate, seed: u64) -> Self {
        Self::with_engine(Engine::new(sample_rate, seed))
    }
}

impl<I: Instrument> Synth<I> {
    /// Envuelve un motor ya creado (todas sus reservas, antes de llegar aquí).
    pub fn with_engine(engine: I) -> Self {
        Self {
            engine,
            block: [StereoFrame::SILENCE; BLOCK_FRAMES],
            peak: StereoFrame::SILENCE,
        }
    }

    /// Acceso mutable al motor (el plugin de la caja le pasa el transporte).
    pub fn engine_mut(&mut self) -> &mut I {
        &mut self.engine
    }

    /// Fija los destinos de los parámetros (suavizados por el motor).
    pub fn set_params(&mut self, params: &I::Params) {
        self.engine.set_params(params);
    }

    /// Procesa un evento de nota en el frame actual.
    pub fn handle_event(&mut self, event: NoteEvent) {
        self.engine.handle_event(event);
    }

    /// Renderiza a dos canales. Se procesan los frames que caben en ambos.
    pub fn render_stereo(&mut self, left: &mut [f32], right: &mut [f32]) {
        let chunks = left
            .chunks_mut(BLOCK_FRAMES)
            .zip(right.chunks_mut(BLOCK_FRAMES));
        for (left, right) in chunks {
            let frames = self.render_block(left.len().min(right.len()));
            for ((l, r), frame) in left.iter_mut().zip(right.iter_mut()).zip(frames) {
                *l = frame.l;
                *r = frame.r;
            }
        }
    }

    /// Renderiza a un solo canal (mezcla `(L + R) / 2`).
    pub fn render_mono(&mut self, out: &mut [f32]) {
        for chunk in out.chunks_mut(BLOCK_FRAMES) {
            let frames = self.render_block(chunk.len());
            for (sample, frame) in chunk.iter_mut().zip(frames) {
                *sample = frame.mono();
            }
        }
    }

    /// Renderiza `frames` (≤ [`BLOCK_FRAMES`]) al búfer interno y actualiza el pico.
    fn render_block(&mut self, frames: usize) -> &[StereoFrame] {
        let block = self.block.get_mut(..frames).unwrap_or_default();
        self.engine.render(block);
        for frame in block.iter() {
            self.peak.l = self.peak.l.max(frame.l.abs());
            self.peak.r = self.peak.r.max(frame.r.abs());
        }
        block
    }

    /// Pico de salida por canal desde la última llamada; lo reinicia.
    pub fn take_peak(&mut self) -> StereoFrame {
        std::mem::replace(&mut self.peak, StereoFrame::SILENCE)
    }

    /// Acceso al motor (métricas y tests).
    pub fn engine(&self) -> &I {
        &self.engine
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::Note;

    fn synth() -> Synth {
        Synth::new(SampleRate::for_render(48_000).unwrap(), 1)
    }

    fn note_on(value: u8) -> NoteEvent {
        NoteEvent::note_on(Note::new(value).unwrap(), 100)
    }

    #[test]
    fn silent_until_a_note_arrives() {
        let mut s = synth();
        let (mut l, mut r) = ([1.0_f32; 300], [1.0_f32; 300]);
        s.render_stereo(&mut l, &mut r);
        assert!(l.iter().chain(&r).all(|x| *x == 0.0));
        s.handle_event(note_on(69));
        s.render_stereo(&mut l, &mut r);
        assert!(l.iter().any(|x| x.abs() > 0.05));
        assert!(r.iter().any(|x| x.abs() > 0.05));
    }

    #[test]
    fn block_size_does_not_change_the_sound() {
        let (mut whole, mut split) = (synth(), synth());
        whole.handle_event(note_on(57));
        split.handle_event(note_on(57));
        let (mut l1, mut r1) = ([0.0_f32; 500], [0.0_f32; 500]);
        whole.render_stereo(&mut l1, &mut r1);
        let (mut l2, mut r2) = ([0.0_f32; 500], [0.0_f32; 500]);
        for (l, r) in l2.chunks_mut(37).zip(r2.chunks_mut(37)) {
            split.render_stereo(l, r);
        }
        assert_eq!(l1, l2);
        assert_eq!(r1, r2);
    }

    #[test]
    fn uneven_channels_render_the_common_length() {
        let mut s = synth();
        s.handle_event(note_on(69));
        let (mut l, mut r) = ([0.0_f32; 200], [9.0_f32; 100]);
        s.render_stereo(&mut l, &mut r);
        assert!(l.get(100..).unwrap().iter().all(|x| *x == 0.0));
        assert!(r.iter().all(|x| x.abs() <= 1.0));
    }

    #[test]
    fn mono_is_the_average_of_both_channels() {
        let (mut stereo, mut mono) = (synth(), synth());
        stereo.handle_event(note_on(64));
        mono.handle_event(note_on(64));
        let (mut l, mut r, mut m) = ([0.0_f32; 256], [0.0_f32; 256], [0.0_f32; 256]);
        stereo.render_stereo(&mut l, &mut r);
        mono.render_mono(&mut m);
        for ((l, r), m) in l.iter().zip(&r).zip(&m) {
            assert!((f32::midpoint(*l, *r) - m).abs() < 1e-7);
        }
    }

    #[test]
    fn peak_tracks_the_output_and_resets() {
        let mut s = synth();
        s.handle_event(note_on(69));
        let (mut l, mut r) = ([0.0_f32; 2_000], [0.0_f32; 2_000]);
        s.render_stereo(&mut l, &mut r);
        let expected = l.iter().fold(0.0_f32, |a, x| a.max(x.abs()));
        let peak = s.take_peak();
        assert!((peak.l - expected).abs() < 1e-7 && peak.l > 0.05);
        assert_eq!(s.take_peak(), StereoFrame::SILENCE);
    }
}
