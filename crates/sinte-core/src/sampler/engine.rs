//! Motor polifónico del sampler (`Sampler`).
//!
//! Reglas por bloque, antes de renderizar (data-model, «Sampler»): (1) si existe `previous` y
//! ninguna voz lo usa, se devuelve por la cola de retiro; (2) si no hay `previous`, la cola de
//! retiro tiene hueco y hay un swap pendiente, se aplica. Así el motor nunca suelta un `Arc`.

use super::buffer::SampleBuffer;
use super::params::SamplerParams;
use super::shared::SamplerShared;
use super::swap::{EngineLink, SampleLink, channel};
use super::voice::SamplerVoice;
use crate::constants::{MASTER_LIMITER_KNEE, MAX_VOICES, PARAM_SMOOTHING_MS};
use crate::effects::Effects;
use crate::engine::pan_gains;
use crate::events::{Note, NoteEvent};
use crate::frame::{SampleRate, StereoFrame};
use crate::instrument::Instrument;
use crate::shaper::soft_knee;
use crate::smoother::Smoother;
use crate::voice_alloc;
use rtrb::PushError;
use std::sync::Arc;

/// Limitador suave de la salida: lineal hasta `MASTER_LIMITER_KNEE`, asíntota 1.
fn limit(x: f32) -> f32 {
    soft_knee(x, MASTER_LIMITER_KNEE, 1.0 - MASTER_LIMITER_KNEE)
}

/// Sampler completo: voces, sample, efectos y salida.
#[derive(Debug)]
pub struct Sampler {
    sample_rate: SampleRate,
    shared: Arc<SamplerShared>,
    voices: [SamplerVoice; MAX_VOICES],
    current: Option<Arc<SampleBuffer>>,
    previous: Option<Arc<SampleBuffer>>,
    current_id: u64,
    link: EngineLink,
    params: SamplerParams,
    effects: Effects,
    volume: Smoother,
    pan: Smoother,
    note_counter: u64,
}

impl Sampler {
    /// Crea el motor (reserva todo aquí) y devuelve también el extremo no-RT de sus colas.
    pub fn new(sample_rate: SampleRate, shared: Arc<SamplerShared>) -> (Self, SampleLink) {
        let params = SamplerParams::default();
        let (link, engine_link) = channel();
        let smoother = |v: f32| Smoother::new(v, PARAM_SMOOTHING_MS, sample_rate);
        let sampler = Self {
            sample_rate,
            shared,
            voices: std::array::from_fn(|_| SamplerVoice::new(&params, sample_rate)),
            current: None,
            previous: None,
            current_id: 0,
            link: engine_link,
            params,
            effects: Effects::new(&params.effects, sample_rate),
            volume: smoother(params.volume),
            pan: smoother(params.pan),
            note_counter: 0,
        };
        (sampler, link)
    }

    /// Frecuencia de muestreo del motor.
    pub const fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    /// Fija el sample sin pasar por la cola (render offline y creación del motor). Corta las
    /// voces. No-RT: puede soltar el sample anterior.
    pub fn set_sample_immediate(&mut self, buffer: Option<Arc<SampleBuffer>>, id: u64) {
        for voice in &mut self.voices {
            voice.stop();
        }
        self.current = buffer;
        self.previous = None;
        self.current_id = id;
        self.shared.publish_sample_id(id);
    }

    /// Id de la carga que suena (0 = sin sample).
    pub const fn sample_id(&self) -> u64 {
        self.current_id
    }

    /// Aplica una instantánea de parámetros (con suavizado). RT.
    pub fn set_params(&mut self, params: &SamplerParams) {
        self.params = *params;
        for voice in &mut self.voices {
            voice.set_params(params);
        }
        self.effects.set_params(&params.effects);
        self.volume.set_target(params.volume);
        self.pan.set_target(params.pan);
    }

    /// Aplica parámetros sin suavizado (al empezar un render offline).
    pub fn set_params_immediate(&mut self, params: &SamplerParams) {
        self.set_params(params);
        self.volume.settle();
        self.pan.settle();
        self.effects.settle();
        for voice in &mut self.voices {
            voice.settle_filter(&params.filter);
        }
    }

    /// Procesa un evento de nota. RT.
    pub fn handle_event(&mut self, event: NoteEvent) {
        match event {
            NoteEvent::NoteOn { note, velocity } => self.note_on(note, velocity),
            NoteEvent::NoteOff { note } => {
                for voice in &mut self.voices {
                    if voice_alloc::VoiceSlot::is_held(voice)
                        && voice_alloc::VoiceSlot::note(voice) == Some(note)
                    {
                        voice.release();
                    }
                }
            }
            NoteEvent::AllNotesOff => {
                for voice in &mut self.voices {
                    voice.release();
                }
            }
        }
    }

    fn note_on(&mut self, note: Note, velocity: u8) {
        // Sin sample, el instrumento no suena (FR-1414).
        let Some(buffer) = self.current.as_deref() else {
            return;
        };
        let index = voice_alloc::pick(&self.voices, note).unwrap_or(0);
        self.note_counter = self.note_counter.wrapping_add(1);
        if let Some(voice) = self.voices.get_mut(index) {
            voice.start(note, velocity, self.note_counter, buffer);
        }
    }

    /// Retira el sample anterior y aplica los swaps pendientes (reglas por bloque). RT.
    fn service_queues(&mut self) {
        loop {
            let in_use = self.voices.iter().any(SamplerVoice::uses_previous);
            if !in_use
                && let Some(previous) = self.previous.take()
                && let Err(PushError::Full(previous)) = self.link.retired.push(previous)
            {
                self.previous = Some(previous);
                return;
            }
            if self.previous.is_some() || self.link.retired.slots() == 0 {
                return;
            }
            let Ok(swap) = self.link.swaps.pop() else {
                return;
            };
            self.previous = self.current.take();
            self.current = swap.buffer;
            self.current_id = swap.id;
            self.shared.publish_sample_id(swap.id);
            for voice in &mut self.voices {
                voice.fade_for_swap();
            }
        }
    }

    fn next_frame(&mut self) -> StereoFrame {
        let volume = self.volume.next_sample();
        let pan = self.pan.next_sample();
        if !self.is_ringing() {
            return StereoFrame::SILENCE;
        }
        let (current, previous) = (self.current.as_deref(), self.previous.as_deref());
        let (mut l, mut r) = (0.0, 0.0);
        for voice in &mut self.voices {
            let frame = voice.next(current, previous);
            l += frame.l;
            r += frame.r;
        }
        let (gain_l, gain_r) = pan_gains(pan);
        let (l, r) = self
            .effects
            .process(l * volume * gain_l, r * volume * gain_r);
        StereoFrame::new(limit(l), limit(r)).sanitized()
    }

    /// Rellena `out` (RT).
    pub fn render(&mut self, out: &mut [StereoFrame]) {
        self.service_queues();
        for frame in out {
            *frame = self.next_frame();
        }
    }

    /// `true` mientras suena alguna voz o la cola de los efectos.
    pub fn is_ringing(&self) -> bool {
        self.active_voices() > 0 || self.effects.is_running()
    }

    /// Voces sonando.
    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| !v.is_idle()).count()
    }
}

impl Instrument for Sampler {
    type Params = SamplerParams;

    fn set_params(&mut self, params: &SamplerParams) {
        Self::set_params(self, params);
    }

    fn handle_event(&mut self, event: NoteEvent) {
        Self::handle_event(self, event);
    }

    fn render(&mut self, out: &mut [StereoFrame]) {
        Self::render(self, out);
    }

    fn active_voices(&self) -> usize {
        Self::active_voices(self)
    }
}
