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
            // Convención MIDI: un Note On con velocidad 0 es un Note Off.
            NoteEvent::NoteOn { note, velocity } if velocity > 0 => self.note_on(note, velocity),
            NoteEvent::NoteOn { note, .. } | NoteEvent::NoteOff { note } => {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::SAMPLER_VELOCITY_RANGE_DB;
    use crate::metrics::EngineMetrics;
    use crate::param_store::ParamSource;
    use crate::phase::SamplePos;
    use crate::sampler::buffer::Channels;
    use crate::sampler::params::SamplerParamId;
    use crate::sampler::voice::velocity_gain;

    const OUT_HZ: u32 = 48_000;

    fn note(n: u8) -> Note {
        Note::new(n).unwrap()
    }

    fn sine(frames: usize) -> Arc<SampleBuffer> {
        let data: Vec<f32> = (0..frames)
            .map(|i| {
                let t = f32::from(u16::try_from(i % 48_000).unwrap()) / 48_000.0;
                (std::f32::consts::TAU * 220.0 * t).sin() * 0.5
            })
            .collect();
        Arc::new(SampleBuffer::new(Channels::Mono, OUT_HZ, data.into()).unwrap())
    }

    fn sampler(set: &[(SamplerParamId, f32)]) -> Sampler {
        let shared = Arc::new(SamplerShared::new(Arc::new(EngineMetrics::new())));
        for (id, value) in set {
            shared.params.set(*id, *value).unwrap();
        }
        let (mut s, _link) = Sampler::new(SampleRate::for_render(OUT_HZ).unwrap(), shared.clone());
        s.set_params_immediate(&shared.snapshot());
        s.set_sample_immediate(Some(sine(48_000)), 1);
        s
    }

    fn render(s: &mut Sampler, frames: usize) -> Vec<StereoFrame> {
        let mut out = vec![StereoFrame::SILENCE; frames];
        s.render(&mut out);
        out
    }

    fn notes(s: &Sampler) -> Vec<u8> {
        let mut n: Vec<u8> = s
            .voices
            .iter()
            .filter(|v| !v.is_idle())
            .filter_map(|v| voice_alloc::VoiceSlot::note(v).map(Note::value))
            .collect();
        n.sort_unstable();
        n
    }

    fn max_step(out: &[StereoFrame]) -> f32 {
        out.windows(2)
            .map(|w| (w[1].l - w[0].l).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn eight_notes_sound_and_the_ninth_steals_the_oldest() {
        let mut s = sampler(&[]);
        for n in 60..68 {
            s.handle_event(NoteEvent::note_on(note(n), 100));
            render(&mut s, 64);
        }
        assert_eq!(s.active_voices(), MAX_VOICES);
        assert_eq!(notes(&s), (60..68).collect::<Vec<_>>());
        s.handle_event(NoteEvent::note_on(note(68), 100));
        // La más antigua (60) cede su voz: mismo índice que daría `voice_alloc::pick`.
        assert_eq!(notes(&s), (61..69).collect::<Vec<_>>());
        assert_eq!(s.active_voices(), MAX_VOICES);
    }

    #[test]
    fn stealing_and_retriggering_fade_the_old_reader_and_restart_at_start() {
        let mut s = sampler(&[(SamplerParamId::Start, 0.25)]);
        let start = SamplePos::from_frame(12_000);
        s.handle_event(NoteEvent::note_on(note(60), 127));
        let steady = render(&mut s, 4_800);
        let normal = max_step(&steady[480..]);
        // Re-disparo de la misma nota: misma voz, lector nuevo en START, el viejo a la cola.
        s.handle_event(NoteEvent::note_on(note(60), 127));
        let voice = s.voices.iter().find(|v| !v.is_idle()).unwrap();
        assert_eq!(voice.main_reader().unwrap().pos(), start, "sin retraso");
        assert_eq!(s.active_voices(), 1);
        let declick = usize::from(voice.declick_frames());
        let mut out = vec![*steady.last().unwrap()];
        out.extend(render(&mut s, declick + 1));
        assert!(
            s.voices.iter().all(|v| v.tail_reader().is_none()),
            "la cola se funde en 3 ms"
        );
        out.extend(render(&mut s, 480));
        assert!(max_step(&out) <= normal + 0.01, "re-disparo sin chasquido");
        // Robo: con 8 voces sostenidas, la 9.ª nota funde la voz robada.
        for n in 61..68 {
            s.handle_event(NoteEvent::note_on(note(n), 127));
        }
        let before = render(&mut s, 4_800);
        let normal = max_step(&before[480..]);
        s.handle_event(NoteEvent::note_on(note(70), 127));
        let stolen = s
            .voices
            .iter()
            .find(|v| voice_alloc::VoiceSlot::note(*v) == Some(note(70)))
            .unwrap();
        assert!(stolen.tail_reader().is_some());
        assert_eq!(stolen.main_reader().unwrap().pos(), start);
        let mut out = vec![*before.last().unwrap()];
        out.extend(render(&mut s, 960));
        assert!(max_step(&out) <= normal + 0.01, "robo sin chasquido");
    }

    /// Pico de una nota con velocidad `v`.
    fn peak(velocity_param: f32, v: u8) -> f32 {
        let mut s = sampler(&[(SamplerParamId::Velocity, velocity_param)]);
        s.handle_event(NoteEvent::note_on(note(60), v));
        render(&mut s, 9_600)
            .iter()
            .map(|f| f.l.abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn velocity_scales_the_level_with_the_r12_curve() {
        for v in [1_u8, 32, 64, 100, 127] {
            let expected =
                10f32.powf((f32::from(v) / 127.0 - 1.0) * SAMPLER_VELOCITY_RANGE_DB / 20.0);
            assert!((velocity_gain(v, 1.0) - expected).abs() < 1e-6, "v = {v}");
            assert!((velocity_gain(v, 0.0) - 1.0).abs() < 1e-6);
        }
        for v in 1..127 {
            assert!(velocity_gain(v, 1.0) < velocity_gain(v + 1, 1.0));
        }
        let (low, mid, high) = (peak(1.0, 1), peak(1.0, 64), peak(1.0, 127));
        assert!(low < mid && mid < high, "{low} < {mid} < {high}");
        let ratio = mid / high;
        assert!((ratio - velocity_gain(64, 1.0)).abs() < 0.01, "{ratio}");
        // VELOCITY = 0: misma ganancia para cualquier velocidad.
        assert!((peak(0.0, 1) - peak(0.0, 127)).abs() < 1e-4);
    }

    #[test]
    fn velocity_zero_is_a_note_off() {
        let mut s = sampler(&[]);
        s.handle_event(NoteEvent::note_on(note(60), 100));
        render(&mut s, 480);
        // También si el evento llega ya construido con velocidad 0.
        s.handle_event(NoteEvent::NoteOn {
            note: note(60),
            velocity: 0,
        });
        assert!(s.voices.iter().all(|v| !voice_alloc::VoiceSlot::is_held(v)));
        render(&mut s, 48_000);
        assert_eq!(s.active_voices(), 0);
        s.handle_event(NoteEvent::NoteOn {
            note: note(62),
            velocity: 0,
        });
        assert_eq!(s.active_voices(), 0, "un Note On con velocidad 0 no suena");
    }
}
