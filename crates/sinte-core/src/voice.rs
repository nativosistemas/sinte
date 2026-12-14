//! Voz de síntesis (spec 003): el estado de UNA nota sonando — oscilador, envolvente de
//! amplitud, filtro y envolvente del filtro. Los parámetros son globales y los fija el motor.
//!
//! RT-safe (Principio I): sin reservas, sin locks y sin caminos de panic.

use crate::constants::{KEY_TRACK_CENTER_NOTE, SUB_MIX_NORMALIZE};
use crate::envelope::{AdsrEnvelope, EnvelopeStage};
use crate::events::Note;
use crate::filter::StereoFilter;
use crate::frame::{SampleRate, StereoFrame};
use crate::noise::Noise;
use crate::oscillator::Oscillator;
use crate::params::{FilterParams, OscillatorParams};
use crate::phase::increment_for;
use crate::pitch::{clamp_frequency, note_hz};
use crate::waveform::Shape;

/// Valores globales que una voz necesita para generar una muestra.
pub struct VoiceContext<'a> {
    /// Forma de onda actual.
    pub shape: &'a dyn Shape,
    /// Desfase del canal izquierdo (Q0.32).
    pub offset_l: u32,
    /// Desfase del canal derecho (Q0.32).
    pub offset_r: u32,
    /// Factor de frecuencia global del canal izquierdo (COARSE + FINE + vibrato − DETUNE/2).
    pub ratio_l: f64,
    /// Factor de frecuencia global del canal derecho (COARSE + FINE + vibrato + DETUNE/2).
    pub ratio_r: f64,
    /// `true` si la afinación se está moviendo (hay que recalcular incrementos).
    pub pitch_moving: bool,
    /// Modulación del corte del filtro en octavas (LFO).
    pub filter_mod_octaves: f32,
    /// Nivel del sub-oscilador 0..=1 (spec 012).
    pub sub_level: f32,
}

/// Una voz.
#[derive(Debug, Clone)]
pub struct Voice {
    sample_rate: SampleRate,
    oscillator: Oscillator,
    envelope: AdsrEnvelope,
    filter: StereoFilter,
    filter_envelope: AdsrEnvelope,
    note: Option<Note>,
    /// Frecuencia sin desplazar de `note` (cacheada: un `exp2` por nota, no por muestra).
    note_hz: f64,
    held: bool,
    age: u64,
    pitch_dirty: bool,
}

/// Aplica tiempos y nivel de sustain a una envolvente.
fn set_times(envelope: &mut AdsrEnvelope, attack: f32, decay: f32, sustain: f32, release: f32) {
    envelope.set_attack_ms(attack);
    envelope.set_decay_ms(decay);
    envelope.set_sustain(sustain);
    envelope.set_release_ms(release);
}

fn set_filter_times(envelope: &mut AdsrEnvelope, f: &FilterParams) {
    set_times(envelope, f.attack_ms, f.decay_ms, f.sustain, f.release_ms);
}

impl Voice {
    /// Voz en silencio con los parámetros dados ya asentados.
    pub fn new(params: &OscillatorParams, sample_rate: SampleRate) -> Self {
        let mut voice = Self {
            sample_rate,
            oscillator: Oscillator::default(),
            envelope: AdsrEnvelope::new(sample_rate),
            filter: StereoFilter::new(&params.filter, sample_rate),
            filter_envelope: AdsrEnvelope::new(sample_rate),
            note: None,
            note_hz: 0.0,
            held: false,
            age: 0,
            pitch_dirty: true,
        };
        voice.set_params(params);
        voice
    }

    /// Aplica los parámetros de envolventes y filtro (destinos de suavizado).
    pub fn set_params(&mut self, p: &OscillatorParams) {
        set_times(
            &mut self.envelope,
            p.attack_ms,
            p.decay_ms,
            p.sustain,
            p.release_ms,
        );
        set_filter_times(&mut self.filter_envelope, &p.filter);
        self.filter.set_targets(&p.filter);
    }

    /// Asienta el filtro en `params` sin suavizado (render offline).
    pub fn settle_filter(&mut self, params: &FilterParams) {
        self.filter = StereoFilter::new(params, self.sample_rate);
        self.pitch_dirty = true;
    }

    /// Empieza (o redispara) `note`. Con `phase_start` la voz arranca desde silencio: reinicia
    /// la fase del oscilador y el estado del filtro. Sin él continúa (legato / robo de voz) y
    /// las envolventes atacan desde su nivel actual.
    pub fn start(&mut self, note: Note, age: u64, phase_start: Option<u32>) {
        self.set_note(note);
        self.held = true;
        self.age = age;
        self.pitch_dirty = true;
        if let Some(start) = phase_start {
            self.oscillator.reset(start);
            self.filter.reset();
        }
        self.envelope.gate_on();
        self.filter_envelope.gate_on();
    }

    /// Cambia de nota sin redisparar las envolventes (legato del modo MONO).
    pub fn glide_to(&mut self, note: Note) {
        self.set_note(note);
        self.pitch_dirty = true;
    }

    fn set_note(&mut self, note: Note) {
        self.note = Some(note);
        self.note_hz = note_hz(note.value());
    }

    /// Suelta la nota: ambas envolventes pasan a release.
    pub fn release(&mut self) {
        self.held = false;
        self.envelope.gate_off();
        self.filter_envelope.gate_off();
    }

    /// Nota asignada (puede estar en release).
    pub const fn note(&self) -> Option<Note> {
        self.note
    }

    /// `true` si la tecla de su nota sigue pulsada.
    pub const fn is_held(&self) -> bool {
        self.held
    }

    /// Orden de llegada de su última nota (mayor = más reciente).
    pub const fn age(&self) -> u64 {
        self.age
    }

    /// `true` si no suena (envolvente de amplitud en reposo).
    pub fn is_idle(&self) -> bool {
        self.envelope.is_idle()
    }

    /// `true` si está en la cola de release.
    pub fn is_releasing(&self) -> bool {
        self.envelope.stage() == EnvelopeStage::Release
    }

    fn update_increments(&mut self, ratio_l: f64, ratio_r: f64) {
        if self.note.is_none() {
            return;
        }
        let sr = self.sample_rate.as_f64();
        let f_l = clamp_frequency(self.note_hz * ratio_l, sr);
        let f_r = clamp_frequency(self.note_hz * ratio_r, sr);
        self.oscillator
            .set_increments(increment_for(f_l, sr), increment_for(f_r, sr));
    }

    /// Siguiente frame de la voz (oscilador → filtro → envolvente), sin volumen ni pan.
    /// Una voz en reposo devuelve silencio sin avanzar su estado.
    pub fn next(&mut self, ctx: &VoiceContext<'_>, noise: &mut Noise) -> StereoFrame {
        if self.is_idle() {
            return StereoFrame::SILENCE;
        }
        if ctx.pitch_moving || self.pitch_dirty {
            self.update_increments(ctx.ratio_l, ctx.ratio_r);
            self.pitch_dirty = false;
        }
        let out = self.oscillator.next_with_sub(
            ctx.shape,
            ctx.offset_l,
            ctx.offset_r,
            noise,
            ctx.sub_level > 0.0,
        );
        let raw = if ctx.sub_level > 0.0 {
            let norm = 1.0 / (1.0 + SUB_MIX_NORMALIZE * ctx.sub_level);
            StereoFrame::new(
                (out.main.l + ctx.sub_level * out.sub.l) * norm,
                (out.main.r + ctx.sub_level * out.sub.r) * norm,
            )
        } else {
            out.main
        };
        let key = self
            .note
            .map_or(KEY_TRACK_CENTER_NOTE, |n| f32::from(n.value()));
        let filter_env = self.filter_envelope.next_sample();
        let (l, r) = self
            .filter
            .process(raw.l, raw.r, filter_env, key, ctx.filter_mod_octaves);
        let amp = self.envelope.next_sample();
        StereoFrame::new(l * amp, r * amp)
    }
}

impl crate::voice_alloc::VoiceSlot for Voice {
    fn is_idle(&self) -> bool {
        Self::is_idle(self)
    }

    fn is_held(&self) -> bool {
        Self::is_held(self)
    }

    fn note(&self) -> Option<Note> {
        Self::note(self)
    }

    fn age(&self) -> u64 {
        Self::age(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Waveform;

    fn voice() -> Voice {
        Voice::new(
            &OscillatorParams::default(),
            SampleRate::for_render(48_000).unwrap(),
        )
    }

    fn ctx() -> VoiceContext<'static> {
        VoiceContext {
            shape: Waveform::Square.shape(),
            offset_l: 0,
            offset_r: 0,
            ratio_l: 1.0,
            ratio_r: 1.0,
            pitch_moving: false,
            filter_mod_octaves: 0.0,
            sub_level: 0.0,
        }
    }

    fn n(v: u8) -> Note {
        Note::new(v).unwrap()
    }

    #[test]
    fn idle_voice_is_silent() {
        let mut v = voice();
        let mut noise = Noise::new(1);
        assert!(v.is_idle());
        assert_eq!(v.next(&ctx(), &mut noise), StereoFrame::SILENCE);
    }

    #[test]
    fn start_sounds_and_release_ends() {
        let mut v = voice();
        let mut noise = Noise::new(1);
        v.start(n(69), 7, Some(0));
        assert_eq!((v.note(), v.age(), v.is_held()), (Some(n(69)), 7, true));
        let peak = (0..960)
            .map(|_| v.next(&ctx(), &mut noise).l.abs())
            .fold(0.0, f32::max);
        assert!(peak > 0.9, "{peak}");
        v.release();
        assert!(v.is_releasing() && !v.is_held());
        for _ in 0..2_000 {
            v.next(&ctx(), &mut noise);
        }
        assert!(v.is_idle());
    }

    #[test]
    fn glide_keeps_the_envelope_running() {
        let mut v = voice();
        let mut noise = Noise::new(1);
        v.start(n(60), 1, Some(0));
        for _ in 0..1_000 {
            v.next(&ctx(), &mut noise);
        }
        v.glide_to(n(64));
        assert_eq!(v.note(), Some(n(64)));
        assert!(!v.is_idle() && !v.is_releasing());
    }
}
