//! Voz del sampler: lector interpolado, envolventes, filtro y declic (research R5, R7, R12).
//!
//! Los lectores no guardan `Arc`: saben si leen el sample actual o el anterior
//! ([`SampleSlot`]) y el motor les presta el buffer en cada frame. Así una voz nunca suelta
//! una referencia en el hilo de audio.

use super::buffer::SampleBuffer;
use super::params::{AmpParams, PlayMode, PlaybackParams, SamplerParams};
use super::region::SampleRegion;
use crate::constants::{SAMPLER_DECLICK_MS, SAMPLER_VELOCITY_RANGE_DB};
use crate::envelope::AdsrEnvelope;
use crate::events::Note;
use crate::filter::StereoFilter;
use crate::frame::{SampleRate, StereoFrame};
use crate::params::FilterParams;
use crate::phase::{SamplePos, sample_increment};
use crate::pitch::pitch_ratio;
use crate::voice_alloc::VoiceSlot;

/// Qué sample lee un lector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleSlot {
    /// El sample que suena ahora.
    Current,
    /// El sample sustituido, mientras se funde.
    Previous,
}

/// Fundido de salida lineal, en frames de salida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fade {
    remaining: u16,
    total: u16,
}

impl Fade {
    fn new(frames: u16) -> Self {
        let frames = frames.max(1);
        Self {
            remaining: frames,
            total: frames,
        }
    }

    /// Ganancia actual (1 → 0).
    fn gain(self) -> f32 {
        f32::from(self.remaining) / f32::from(self.total)
    }
}

/// Lectura que se abandona con un fundido cruzado corto cuando el loop cambia de sitio y la
/// posición no puede seguir de forma continua (research R6, R7).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Jump {
    pos: SamplePos,
    fade: Fade,
}

/// Convierte un frame `u32` en índice.
fn index_of(frame: u32) -> usize {
    usize::try_from(frame).unwrap_or(usize::MAX)
}

/// Mezcla lineal de dos frames: `a·(1 − t) + b·t`.
fn mix(a: StereoFrame, b: StereoFrame, t: f32) -> StereoFrame {
    StereoFrame::new(a.l + (b.l - a.l) * t, a.r + (b.r - a.r) * t)
}

/// Lector de un sample: posición Q32.32, incremento y región.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reader {
    slot: SampleSlot,
    pos: SamplePos,
    increment: u64,
    region: SampleRegion,
    fade: Option<Fade>,
    jump: Option<Jump>,
}

impl Reader {
    /// Lector al principio de `region`.
    pub const fn new(slot: SampleSlot, region: SampleRegion, increment: u64) -> Self {
        Self {
            slot,
            pos: SamplePos::from_frame(region.start),
            increment,
            region,
            fade: None,
            jump: None,
        }
    }

    /// Qué sample lee.
    pub const fn slot(&self) -> SampleSlot {
        self.slot
    }

    /// Posición actual.
    pub const fn pos(&self) -> SamplePos {
        self.pos
    }

    /// Región vigente (se recalcula en cada vuelta del loop).
    pub const fn region(&self) -> SampleRegion {
        self.region
    }

    /// Cambia el incremento (afinación en vivo).
    pub const fn set_increment(&mut self, increment: u64) {
        self.increment = increment;
    }

    /// Empieza un fundido a 0 en `frames` frames de salida (si ya hay uno más corto, se
    /// conserva).
    pub fn start_fade(&mut self, frames: u16) {
        let fade = Fade::new(frames);
        if self.fade.is_none_or(|f| f.remaining > fade.remaining) {
            self.fade = Some(fade);
        }
    }

    /// `true` si ya no va a sonar más (llegó al final de la región o terminó su fundido).
    pub fn is_finished(&self) -> bool {
        self.pos.frame() >= index_of(self.region.end) || self.fade.is_some_and(|f| f.remaining == 0)
    }

    /// Frames de salida que faltan para llegar al final de la región (saturado a `u16`).
    fn frames_until_end(&self) -> u16 {
        if self.increment == 0 {
            return u16::MAX;
        }
        let end = SamplePos::from_frame(self.region.end).0;
        let left = end.saturating_sub(self.pos.0) / self.increment;
        u16::try_from(left).unwrap_or(u16::MAX)
    }

    /// Frame interpolado en `pos`. En LOOP, el frame que sigue a LOOP END − 1 es LOOP START;
    /// si no, más allá del final de la región hay silencio.
    fn read(&self, buffer: &SampleBuffer, pos: SamplePos, looping: bool) -> StereoFrame {
        let index = pos.frame();
        let a = buffer.frame(index);
        let next = index.saturating_add(1);
        let b = if looping && next == index_of(self.region.loop_end) {
            buffer.frame(index_of(self.region.loop_start))
        } else if next < index_of(self.region.end) {
            buffer.frame(next)
        } else {
            StereoFrame::SILENCE
        };
        mix(a, b, pos.fraction())
    }

    /// Al llegar a LOOP END: vuelve `loop_len` frames atrás (conservando la fracción) y
    /// recalcula la región con los parámetros actuales. Si las marcas se movieron y la
    /// posición ya no cae dentro del loop nuevo, salta a LOOP START con un fundido cruzado
    /// de `declick` frames desde la lectura anterior.
    fn wrap(&mut self, frames: u32, playback: &PlaybackParams, declick: u16) {
        let old = self.region;
        if self.pos.frame() < index_of(old.loop_end) {
            return;
        }
        let back = self.pos.retreated(old.loop_end - old.loop_start);
        let new = SampleRegion::new(playback, frames);
        let at = back.frame();
        let continuous = at >= index_of(new.start) && at < index_of(new.loop_end - new.xfade);
        if new == old || continuous {
            self.pos = if at < index_of(new.loop_end) {
                back
            } else {
                // Loop más corto que un paso (sample diminuto y nota muy aguda).
                back.at_frame(new.loop_start)
            };
        } else {
            self.jump = Some(Jump {
                pos: back,
                fade: Fade::new(declick),
            });
            self.pos = back.at_frame(new.loop_start);
        }
        self.region = new;
    }

    /// Siguiente frame con interpolación lineal, o `None` cuando el lector terminó. En
    /// ONE-SHOT se funde a 0 en los últimos `declick` frames antes de END; en LOOP da la
    /// vuelta en LOOP END con el crossfade de research R6. RT.
    pub fn next(
        &mut self,
        buffer: Option<&SampleBuffer>,
        declick: u16,
        playback: &PlaybackParams,
    ) -> Option<StereoFrame> {
        let buffer = buffer?;
        let looping = playback.mode == PlayMode::Loop;
        if looping {
            self.wrap(buffer.frames(), playback, declick);
        }
        let index = self.pos.frame();
        if index >= index_of(self.region.end) {
            return None;
        }
        let mut gain = 1.0;
        if let Some(fade) = &mut self.fade {
            if fade.remaining == 0 {
                return None;
            }
            gain = fade.gain();
            fade.remaining -= 1;
        }
        let declick = declick.max(1);
        if !looping {
            let until_end = self.frames_until_end();
            if until_end < declick {
                gain *= f32::from(until_end) / f32::from(declick);
            }
        }
        let mut frame = self.read(buffer, self.pos, looping);
        let r = self.region;
        if looping && r.xfade > 0 {
            let from = r.loop_end - r.xfade;
            if index >= index_of(from) {
                let t = self.pos.progress(from, r.xfade);
                let before = self.pos.retreated(r.loop_end - r.loop_start);
                frame = mix(frame, self.read(buffer, before, true), t);
            }
        }
        if let Some(jump) = &mut self.jump {
            let old = buffer.frame(jump.pos.frame());
            let old_next = buffer.frame(jump.pos.frame().saturating_add(1));
            let old = mix(old, old_next, jump.pos.fraction());
            frame = mix(frame, old, jump.fade.gain());
            jump.pos = jump.pos.advanced(self.increment);
            jump.fade.remaining -= 1;
            if jump.fade.remaining == 0 {
                self.jump = None;
            }
        }
        self.pos = self.pos.advanced(self.increment);
        Some(StereoFrame::new(frame.l * gain, frame.r * gain))
    }
}

/// Ganancia de velocidad (research R12): `10^((v/127 − 1) · VELOCITY · 36 / 20)`.
pub fn velocity_gain(velocity: u8, sensitivity: f32) -> f32 {
    let v = f32::from(velocity.clamp(1, 127)) / 127.0;
    10f32.powf((v - 1.0) * sensitivity.clamp(0.0, 1.0) * SAMPLER_VELOCITY_RANGE_DB / 20.0)
}

/// Incremento Q32.32 de `note` con la afinación de `playback` y la relación de frecuencias
/// `rate_ratio` (`sr_sample / sr_salida`).
pub fn playback_increment(note: Note, playback: &PlaybackParams, rate_ratio: f64) -> u64 {
    let semitones = f64::from(note.value()) - f64::from(playback.root.value())
        + f64::from(playback.transpose_semitones);
    sample_increment(pitch_ratio(semitones, f64::from(playback.fine_cents)) * rate_ratio)
}

/// Aplica tiempos y nivel de sustain a una envolvente.
fn set_times(envelope: &mut AdsrEnvelope, attack: f32, decay: f32, sustain: f32, release: f32) {
    envelope.set_attack_ms(attack);
    envelope.set_decay_ms(decay);
    envelope.set_sustain(sustain);
    envelope.set_release_ms(release);
}

/// Una voz del sampler.
#[derive(Debug, Clone)]
pub struct SamplerVoice {
    sample_rate: SampleRate,
    note: Option<Note>,
    age: u64,
    held: bool,
    main: Option<Reader>,
    tail: Option<Reader>,
    amp_env: AdsrEnvelope,
    filter_env: AdsrEnvelope,
    filter: StereoFilter,
    gain: f32,
    amp: AmpParams,
    filter_params: FilterParams,
    playback: PlaybackParams,
    rate_ratio: f64,
    declick: u16,
}

impl SamplerVoice {
    /// Voz en silencio con los parámetros dados.
    pub fn new(params: &SamplerParams, sample_rate: SampleRate) -> Self {
        let declick =
            u16::try_from(sample_rate.samples_for_ms(SAMPLER_DECLICK_MS)).unwrap_or(u16::MAX);
        let mut voice = Self {
            sample_rate,
            note: None,
            age: 0,
            held: false,
            main: None,
            tail: None,
            amp_env: AdsrEnvelope::new(sample_rate),
            filter_env: AdsrEnvelope::new(sample_rate),
            filter: StereoFilter::new(&params.filter, sample_rate),
            gain: 1.0,
            amp: params.amp,
            filter_params: params.filter,
            playback: params.playback,
            rate_ratio: 1.0,
            declick,
        };
        voice.set_params(params);
        voice
    }

    /// Frames del fundido de declic (3 ms) a la frecuencia de salida.
    pub const fn declick_frames(&self) -> u16 {
        self.declick
    }

    /// Aplica parámetros: envolventes, filtro y afinación de la nota que suena.
    pub fn set_params(&mut self, p: &SamplerParams) {
        self.amp = p.amp;
        self.filter_params = p.filter;
        let a = &p.amp;
        set_times(
            &mut self.amp_env,
            a.attack_ms,
            a.decay_ms,
            a.sustain,
            a.release_ms,
        );
        let f = &p.filter;
        set_times(
            &mut self.filter_env,
            f.attack_ms,
            f.decay_ms,
            f.sustain,
            f.release_ms,
        );
        self.filter.set_targets(&p.filter);
        if self.playback != p.playback {
            self.playback = p.playback;
            if let (Some(note), Some(main)) = (self.note, &mut self.main) {
                main.set_increment(playback_increment(note, &self.playback, self.rate_ratio));
            }
        }
    }

    /// Asienta el filtro sin suavizado (render offline).
    pub fn settle_filter(&mut self, params: &FilterParams) {
        self.filter = StereoFilter::new(params, self.sample_rate);
    }

    /// Empieza `note` sobre `buffer` (el sample actual). Si la voz ya sonaba, su lector pasa a
    /// la cola y se funde en 3 ms mientras el nuevo empieza sin retraso (research R7).
    pub fn start(&mut self, note: Note, velocity: u8, age: u64, buffer: &SampleBuffer) {
        if self.is_idle() {
            self.reset_envelopes();
            self.filter.reset();
        } else if let Some(mut old) = self.main.take() {
            old.start_fade(self.declick);
            self.tail = Some(old);
        }
        self.note = Some(note);
        self.age = age;
        self.held = true;
        self.gain = velocity_gain(velocity, self.amp.velocity);
        self.rate_ratio = f64::from(buffer.sample_rate_hz()) / self.sample_rate.as_f64();
        let increment = playback_increment(note, &self.playback, self.rate_ratio);
        self.main = Some(Reader::new(
            SampleSlot::Current,
            SampleRegion::new(&self.playback, buffer.frames()),
            increment,
        ));
        self.amp_env.gate_on();
        self.filter_env.gate_on();
    }

    /// Suelta la nota: ambas envolventes pasan a release.
    pub fn release(&mut self) {
        self.held = false;
        self.amp_env.gate_off();
        self.filter_env.gate_off();
    }

    /// El sample cambió: los lectores pasan a leer el anterior y se funden en 3 ms.
    pub fn fade_for_swap(&mut self) {
        for reader in [&mut self.main, &mut self.tail].into_iter().flatten() {
            reader.slot = SampleSlot::Previous;
            reader.start_fade(self.declick);
        }
    }

    /// `true` si algún lector lee el sample anterior.
    pub fn uses_previous(&self) -> bool {
        [self.main, self.tail]
            .iter()
            .flatten()
            .any(|r| r.slot == SampleSlot::Previous)
    }

    /// Silencia la voz al instante (cambio inmediato de sample, fuera del hilo de audio).
    pub fn stop(&mut self) {
        self.main = None;
        self.tail = None;
        self.held = false;
    }

    fn reset_envelopes(&mut self) {
        self.amp_env = AdsrEnvelope::new(self.sample_rate);
        self.filter_env = AdsrEnvelope::new(self.sample_rate);
        let (a, f) = (self.amp, self.filter_params);
        set_times(
            &mut self.amp_env,
            a.attack_ms,
            a.decay_ms,
            a.sustain,
            a.release_ms,
        );
        set_times(
            &mut self.filter_env,
            f.attack_ms,
            f.decay_ms,
            f.sustain,
            f.release_ms,
        );
    }

    /// `true` si no suena.
    pub const fn is_idle(&self) -> bool {
        self.main.is_none() && self.tail.is_none()
    }

    /// Lector principal (para pruebas y para la GUI).
    pub const fn main_reader(&self) -> Option<&Reader> {
        self.main.as_ref()
    }

    /// Lector de cola que se está fundiendo, si hay (para pruebas).
    pub const fn tail_reader(&self) -> Option<&Reader> {
        self.tail.as_ref()
    }

    /// Siguiente frame (lectores → filtro → envolvente → velocidad), sin volumen ni pan. RT.
    pub fn next(
        &mut self,
        current: Option<&SampleBuffer>,
        previous: Option<&SampleBuffer>,
    ) -> StereoFrame {
        if self.is_idle() {
            return StereoFrame::SILENCE;
        }
        let declick = self.declick;
        let mut raw = StereoFrame::SILENCE;
        for reader in [&mut self.main, &mut self.tail] {
            if let Some(r) = reader {
                let buffer = match r.slot {
                    SampleSlot::Current => current,
                    SampleSlot::Previous => previous,
                };
                if let Some(frame) = r.next(buffer, declick, &self.playback) {
                    raw.l += frame.l;
                    raw.r += frame.r;
                }
                if r.is_finished() || buffer.is_none() {
                    *reader = None;
                }
            }
        }
        let key = self.note.map_or(60.0, |n| f32::from(n.value()));
        let filter_env = self.filter_env.next_sample();
        let (l, r) = self.filter.process(raw.l, raw.r, filter_env, key, 0.0);
        let amp = self.amp_env.next_sample() * self.gain;
        if self.amp_env.is_idle() {
            self.stop();
        }
        StereoFrame::new(l * amp, r * amp)
    }
}

impl VoiceSlot for SamplerVoice {
    fn is_idle(&self) -> bool {
        Self::is_idle(self)
    }

    fn is_held(&self) -> bool {
        self.held
    }

    fn note(&self) -> Option<Note> {
        self.note
    }

    fn age(&self) -> u64 {
        self.age
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::buffer::Channels;

    fn buffer(values: &[f32]) -> SampleBuffer {
        SampleBuffer::new(Channels::Mono, 48_000, values.to_vec().into()).unwrap()
    }

    fn one_shot() -> PlaybackParams {
        SamplerParams::default().playback
    }

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap()
    }

    #[test]
    fn linear_interpolation_between_two_frames() {
        let b = buffer(&[0.0, 1.0, 1.0, 1.0]);
        // Incremento de un cuarto de frame.
        let mut reader = Reader::new(SampleSlot::Current, SampleRegion::whole(4), 1 << 30);
        let got: Vec<f32> = (0..3)
            .map(|_| reader.next(Some(&b), 1, &one_shot()).unwrap().l)
            .collect();
        assert_eq!(got, vec![0.0, 0.25, 0.5]);
    }

    #[test]
    fn last_frame_is_read_and_then_the_reader_ends() {
        let b = buffer(&[0.5, 0.5, 0.5]);
        let mut reader = Reader::new(SampleSlot::Current, SampleRegion::whole(3), 1 << 32);
        for _ in 0..3 {
            assert!(reader.next(Some(&b), 1, &one_shot()).is_some());
        }
        assert_eq!(reader.next(Some(&b), 1, &one_shot()), None);
        assert_eq!(reader.next(None, 1, &one_shot()), None);
    }

    #[test]
    fn one_shot_fades_before_end() {
        let b = buffer(&[1.0; 100]);
        let mut reader = Reader::new(SampleSlot::Current, SampleRegion::whole(100), 1 << 32);
        let out: Vec<f32> =
            std::iter::from_fn(|| reader.next(Some(&b), 10, &one_shot()).map(|f| f.l)).collect();
        assert_eq!(out.len(), 100);
        assert!((out[50] - 1.0).abs() < f32::EPSILON);
        assert!(out[99] < 0.11);
        assert!(out.windows(2).all(|w| (w[1] - w[0]).abs() <= 0.11));
    }

    #[test]
    fn explicit_fade_ends_the_reader() {
        let b = buffer(&[1.0; 100]);
        let mut reader = Reader::new(SampleSlot::Current, SampleRegion::whole(100), 1 << 32);
        reader.start_fade(4);
        let out: Vec<f32> =
            std::iter::from_fn(|| reader.next(Some(&b), 1, &one_shot()).map(|f| f.l)).collect();
        assert_eq!(out, vec![1.0, 0.75, 0.5, 0.25]);
    }

    #[test]
    fn voice_goes_idle_at_end_in_one_shot() {
        let b = buffer(&[0.5; 480]);
        let mut voice = SamplerVoice::new(&SamplerParams::default(), sr());
        voice.start(Note::new(60).unwrap(), 127, 1, &b);
        assert!(!voice.is_idle());
        for _ in 0..480 {
            voice.next(Some(&b), None);
        }
        assert!(voice.is_idle());
        assert_eq!(voice.next(Some(&b), None), StereoFrame::SILENCE);
    }

    #[test]
    fn note_off_releases_without_clicks() {
        // Seno de 0 dBFS a 440 Hz, 1 s.
        let step = std::f32::consts::TAU * 440.0 / 48_000.0;
        let mut phase = 0.0_f32;
        let sine: Vec<f32> = (0..48_000)
            .map(|_| {
                phase += step;
                phase.sin()
            })
            .collect();
        let b = buffer(&sine);
        let mut voice = SamplerVoice::new(&SamplerParams::default(), sr());
        voice.start(Note::new(60).unwrap(), 127, 1, &b);
        let mut prev = 0.0_f32;
        let mut max_jump = 0.0_f32;
        let mut max_step_signal = 0.0_f32;
        for i in 0..20_000 {
            if i == 4_800 {
                voice.release();
            }
            let x = voice.next(Some(&b), None).l;
            let step = (x - prev).abs();
            if i < 4_800 {
                max_step_signal = max_step_signal.max(step);
            } else {
                max_jump = max_jump.max(step);
            }
            prev = x;
        }
        // El release no añade saltos mayores que los del propio seno.
        assert!(
            max_jump <= max_step_signal + 0.01,
            "{max_jump} vs {max_step_signal}"
        );
        assert!(voice.is_idle());
    }

    #[test]
    fn velocity_curve() {
        assert!((velocity_gain(127, 1.0) - 1.0).abs() < 1e-6);
        assert!((velocity_gain(1, 0.0) - 1.0).abs() < 1e-6);
        assert!(velocity_gain(64, 1.0) < velocity_gain(100, 1.0));
        assert!(velocity_gain(1, 1.0) < 0.02);
    }
}
