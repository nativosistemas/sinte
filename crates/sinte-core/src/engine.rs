//! Motor de síntesis polifónico (spec 003): `MAX_VOICES` voces preasignadas en modo POLY o
//! una sola voz con legato en modo MONO. Todo método de render es RT-safe (Principio I):
//! sin reservas, sin locks, sin E/S y sin caminos de panic.

use crate::constants::{
    CENTS_PER_SEMITONE, LFO_OUTPUT_SMOOTHING_MS, MASTER_LIMITER_KNEE, MAX_LFO_FILTER_OCTAVES,
    MAX_PULSE_DUTY, MAX_PWM_SWING, MAX_VOICES, MIN_PULSE_DUTY, PARAM_SMOOTHING_MS, POLY_VOICE_GAIN,
};
use crate::effects::Effects;
use crate::events::{Note, NoteEvent};
use crate::frame::{SampleRate, StereoFrame};
use crate::lfo::Lfo;
use crate::noise::Noise;
use crate::note_stack::NoteStack;
use crate::params::{LfoParams, OscillatorParams, VoiceMode, Waveform};
use crate::phase::cycles_to_phase;
use crate::pitch::pitch_ratio;
use crate::shaper::soft_knee;
use crate::smoother::Smoother;
use crate::voice::{Voice, VoiceContext};
use crate::waveform::{Pulse, SawPulse, Shape};
use std::f32::consts::FRAC_PI_4;

/// Parámetros continuos suavizados.
#[derive(Debug, Clone)]
struct Smoothed {
    pitch_semitones: Smoother,
    detune_cents: Smoother,
    phase_offset: Smoother,
    stereo_phase: Smoother,
    pan: Smoother,
    volume: Smoother,
    polarity: Smoother,
    sub_level: Smoother,
    pulse_width: Smoother,
}

impl Smoothed {
    fn new(p: &OscillatorParams, sample_rate: SampleRate) -> Self {
        let s = |v: f32| Smoother::new(v, PARAM_SMOOTHING_MS, sample_rate);
        Self {
            pitch_semitones: s(pitch_semitones(p)),
            detune_cents: s(p.detune_cents),
            phase_offset: s(p.phase_offset),
            stereo_phase: s(p.stereo_phase),
            pan: s(p.pan),
            volume: s(p.volume),
            polarity: s(polarity(p)),
            sub_level: s(p.sub_level),
            pulse_width: s(p.pulse_width),
        }
    }

    fn set_targets(&mut self, p: &OscillatorParams) {
        self.pitch_semitones.set_target(pitch_semitones(p));
        self.detune_cents.set_target(p.detune_cents);
        self.phase_offset.set_target(p.phase_offset);
        self.stereo_phase.set_target(p.stereo_phase);
        self.pan.set_target(p.pan);
        self.volume.set_target(p.volume);
        self.polarity.set_target(polarity(p));
        self.sub_level.set_target(p.sub_level);
        self.pulse_width.set_target(p.pulse_width);
    }
}

fn pitch_semitones(p: &OscillatorParams) -> f32 {
    f32::from(p.coarse_semitones) + p.fine_cents / 100.0
}

fn polarity(p: &OscillatorParams) -> f32 {
    if p.invert { -1.0 } else { 1.0 }
}

/// Ganancias de panorama de potencia constante (−3 dB al centro).
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let theta = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    (theta.cos(), theta.sin())
}

/// Valores derivados caros (trigonometría, conversión a Q0.32) cacheados mientras sus
/// parámetros suavizados no cambian.
#[derive(Debug, Clone, Copy, Default)]
struct Derived {
    offset_l: u32,
    offset_r: u32,
    gain_l: f32,
    gain_r: f32,
}

impl Derived {
    fn set_phases(&mut self, phase_offset: f32, stereo_phase: f32) {
        self.offset_l = cycles_to_phase(phase_offset);
        self.offset_r = self.offset_l.wrapping_add(cycles_to_phase(stereo_phase));
    }

    fn set_pan(&mut self, pan: f32) {
        (self.gain_l, self.gain_r) = pan_gains(pan);
    }
}

/// Ganancia por voz de cada modo.
const fn mode_gain(mode: VoiceMode) -> f32 {
    match mode {
        VoiceMode::Mono => 1.0,
        VoiceMode::Poly => POLY_VOICE_GAIN,
    }
}

/// Limitador suave de la salida: lineal hasta `MASTER_LIMITER_KNEE`, asíntota 1.
fn limit(x: f32) -> f32 {
    soft_knee(x, MASTER_LIMITER_KNEE, 1.0 - MASTER_LIMITER_KNEE)
}

/// Valores globales de una muestra, ya avanzados los suavizadores.
#[derive(Debug, Clone, Copy)]
struct Globals {
    pitch: f32,
    detune: f32,
    pitch_moving: bool,
    gain: f32,
    filter_mod_octaves: f32,
    sub_level: f32,
    /// Ciclo de trabajo de la onda PULSE (PW + PWM, acotado).
    pulse_duty: f32,
}

/// LFO y sus profundidades suavizadas (spec 004).
#[derive(Debug, Clone)]
struct LfoSection {
    lfo: Lfo,
    output: Smoother,
    pitch_cents: Smoother,
    amp_depth: Smoother,
    filter_depth: Smoother,
    pwm_depth: Smoother,
}

/// Modulaciones del LFO en una muestra.
#[derive(Debug, Clone, Copy)]
struct LfoMod {
    pitch_semitones: f32,
    /// `true` si el vibrato puede estar moviendo el pitch.
    pitch_active: bool,
    tremolo_gain: f32,
    filter_octaves: f32,
    /// Desviación del ciclo de trabajo del pulso (fracción del periodo).
    pwm: f32,
}

impl LfoMod {
    /// Sin modulación.
    const NEUTRAL: Self = Self {
        pitch_semitones: 0.0,
        pitch_active: false,
        tremolo_gain: 1.0,
        filter_octaves: 0.0,
        pwm: 0.0,
    };
}

/// Cents por semitono en `f32` (el valor `f64` es exacto en `f32`).
#[allow(clippy::cast_possible_truncation)]
const CENTS_PER_SEMITONE_F32: f32 = CENTS_PER_SEMITONE as f32;

impl LfoSection {
    fn new(p: &LfoParams, sample_rate: SampleRate) -> Self {
        let s = |v: f32| Smoother::new(v, PARAM_SMOOTHING_MS, sample_rate);
        Self {
            lfo: Lfo::new(sample_rate, p.rate_hz, p.wave),
            output: Smoother::new(0.0, LFO_OUTPUT_SMOOTHING_MS, sample_rate),
            pitch_cents: s(p.pitch_cents),
            amp_depth: s(p.amp_depth),
            filter_depth: s(p.filter_depth),
            pwm_depth: s(p.pwm_depth),
        }
    }

    fn set_params(&mut self, p: &LfoParams) {
        self.lfo.set_wave(p.wave);
        self.lfo.set_rate_hz(p.rate_hz);
        self.pitch_cents.set_target(p.pitch_cents);
        self.amp_depth.set_target(p.amp_depth);
        self.filter_depth.set_target(p.filter_depth);
        self.pwm_depth.set_target(p.pwm_depth);
    }

    /// Asienta las profundidades (render offline) conservando la fase.
    fn settle(&mut self) {
        self.pitch_cents.settle();
        self.amp_depth.settle();
        self.filter_depth.settle();
        self.pwm_depth.settle();
    }

    /// Reinicia el ciclo y asienta la salida suavizada en su valor inicial.
    fn restart(&mut self, noise: &mut Noise) {
        self.lfo.reset(noise);
        self.output.reset(self.lfo.value());
    }

    /// `true` si alguna profundidad es o va a ser distinta de 0.
    fn has_destination(&self) -> bool {
        [
            &self.pitch_cents,
            &self.amp_depth,
            &self.filter_depth,
            &self.pwm_depth,
        ]
        .iter()
        .any(|d| !d.is_settled() || d.current() != 0.0)
    }

    fn next(&mut self, noise: &mut Noise) -> LfoMod {
        if !self.has_destination() {
            self.lfo.advance(noise);
            return LfoMod::NEUTRAL;
        }
        self.output.set_target(self.lfo.next(noise));
        let value = self.output.next_sample();
        let pitch_active = !self.pitch_cents.is_settled() || self.pitch_cents.current() != 0.0;
        let cents = self.pitch_cents.next_sample();
        let tremolo = self.amp_depth.next_sample();
        LfoMod {
            pitch_semitones: value * cents / CENTS_PER_SEMITONE_F32,
            pitch_active,
            // ≤ 1 siempre: el trémolo solo baja el volumen (FR-305).
            tremolo_gain: 1.0 - tremolo * (1.0 + value) / 2.0,
            filter_octaves: value * self.filter_depth.next_sample() * MAX_LFO_FILTER_OCTAVES,
            pwm: value * self.pwm_depth.next_sample() * MAX_PWM_SWING,
        }
    }
}

/// Motor de síntesis.
#[derive(Debug, Clone)]
pub struct Engine {
    sample_rate: SampleRate,
    voices: [Voice; MAX_VOICES],
    /// Notas pulsadas del modo MONO (prioridad a la última).
    notes: NoteStack,
    noise: Noise,
    waveform: Waveform,
    phase_rand: f32,
    mode: VoiceMode,
    /// Contador de Note On: edad de cada voz para el robo.
    note_counter: u64,
    voice_gain: Smoother,
    /// Factores de frecuencia globales (L, R), recalculados solo si la afinación se mueve.
    ratios: (f64, f64),
    lfo: LfoSection,
    effects: Effects,
    derived: Derived,
    derived_dirty: bool,
    smoothed: Smoothed,
}

impl Engine {
    /// Crea el motor con parámetros por defecto y la semilla dada.
    pub fn new(sample_rate: SampleRate, seed: u64) -> Self {
        let params = OscillatorParams::default();
        Self {
            sample_rate,
            voices: std::array::from_fn(|_| Voice::new(&params, sample_rate)),
            notes: NoteStack::new(),
            noise: Noise::new(seed),
            waveform: params.waveform,
            phase_rand: params.phase_rand,
            mode: params.voice_mode,
            note_counter: 0,
            voice_gain: Smoother::new(
                mode_gain(params.voice_mode),
                PARAM_SMOOTHING_MS,
                sample_rate,
            ),
            ratios: (1.0, 1.0),
            lfo: LfoSection::new(&params.lfo, sample_rate),
            effects: Effects::new(&params.effects, sample_rate),
            derived: Derived::default(),
            derived_dirty: true,
            smoothed: Smoothed::new(&params, sample_rate),
        }
    }

    /// Frecuencia de muestreo del motor.
    pub const fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    /// Aplica una instantánea de parámetros (fija destinos de suavizado). Cambiar de modo
    /// de voces libera todas las notas.
    pub fn set_params(&mut self, params: &OscillatorParams) {
        if params.voice_mode != self.mode {
            self.release_all();
            self.mode = params.voice_mode;
            self.voice_gain.set_target(mode_gain(self.mode));
        }
        self.waveform = params.waveform;
        self.phase_rand = params.phase_rand;
        for voice in &mut self.voices {
            voice.set_params(params);
        }
        self.lfo.set_params(&params.lfo);
        self.effects.set_params(&params.effects);
        self.smoothed.set_targets(params);
    }

    /// Aplica parámetros sin suavizado (útil al inicializar un render offline).
    pub fn set_params_immediate(&mut self, params: &OscillatorParams) {
        self.set_params(params);
        self.smoothed = Smoothed::new(params, self.sample_rate);
        self.voice_gain.reset(mode_gain(self.mode));
        self.lfo.settle();
        self.effects.settle();
        for voice in &mut self.voices {
            voice.settle_filter(&params.filter);
        }
        self.derived_dirty = true;
    }

    /// Procesa un evento de nota.
    pub fn handle_event(&mut self, event: NoteEvent) {
        if matches!(event, NoteEvent::NoteOn { .. }) && !self.is_active() {
            // Inicio predecible del LFO cuando la música empieza desde silencio (FR-303).
            self.lfo.restart(&mut self.noise);
        }
        match (event, self.mode) {
            (NoteEvent::NoteOn { note, .. }, VoiceMode::Mono) => self.mono_note_on(note),
            (NoteEvent::NoteOn { note, .. }, VoiceMode::Poly) => self.poly_note_on(note),
            (NoteEvent::NoteOff { note }, VoiceMode::Mono) => self.mono_note_off(note),
            (NoteEvent::NoteOff { note }, VoiceMode::Poly) => self.poly_note_off(note),
            (NoteEvent::AllNotesOff, _) => self.release_all(),
        }
    }

    fn release_all(&mut self) {
        self.notes.clear();
        for voice in &mut self.voices {
            voice.release();
        }
    }

    fn mono_note_on(&mut self, note: Note) {
        let from_silence = self.voices.first().is_some_and(Voice::is_idle);
        if !self.notes.push(note) {
            return;
        }
        let phase = from_silence.then(|| self.phase_start());
        let age = self.next_age();
        if let Some(voice) = self.voices.first_mut() {
            voice.start(note, age, phase);
        }
    }

    fn mono_note_off(&mut self, note: Note) {
        if !self.notes.remove(note) {
            return;
        }
        let top = self.notes.top();
        if let Some(voice) = self.voices.first_mut() {
            match top {
                Some(top) => voice.glide_to(top),
                None => voice.release(),
            }
        }
    }

    fn poly_note_on(&mut self, note: Note) {
        let index = self.voice_for(note);
        let from_silence = self.voices.get(index).is_some_and(Voice::is_idle);
        let phase = from_silence.then(|| self.phase_start());
        let age = self.next_age();
        if let Some(voice) = self.voices.get_mut(index) {
            voice.start(note, age, phase);
        }
    }

    fn poly_note_off(&mut self, note: Note) {
        for voice in &mut self.voices {
            if voice.is_held() && voice.note() == Some(note) {
                voice.release();
            }
        }
    }

    /// Voz para una nota nueva (FR-203): la que ya suena con esa nota, una libre, la
    /// liberada más antigua o, en último caso, la más antigua.
    fn voice_for(&self, note: Note) -> usize {
        let voices = self.voices.iter().enumerate();
        let oldest = |(_, v): &(usize, &Voice)| v.age();
        voices
            .clone()
            .find(|(_, v)| !v.is_idle() && v.note() == Some(note))
            .or_else(|| voices.clone().find(|(_, v)| v.is_idle()))
            .or_else(|| {
                voices
                    .clone()
                    .filter(|(_, v)| !v.is_held())
                    .min_by_key(oldest)
            })
            .or_else(|| voices.clone().min_by_key(oldest))
            .map_or(0, |(i, _)| i)
    }

    fn next_age(&mut self) -> u64 {
        self.note_counter = self.note_counter.wrapping_add(1);
        self.note_counter
    }

    /// Fase inicial de una nota que empieza desde silencio (PHASE RAND).
    fn phase_start(&mut self) -> u32 {
        if self.phase_rand > 0.0 {
            // 24 bits aleatorios → [0, 1) exacto en f32.
            #[allow(clippy::cast_precision_loss)]
            let unit = (self.noise.next_u32() >> 8) as f32 / 16_777_216.0;
            cycles_to_phase(unit * self.phase_rand)
        } else {
            0
        }
    }

    /// Avanza los suavizadores globales y actualiza los valores derivados.
    fn advance_globals(&mut self) -> Globals {
        // Se mira si cada suavizador se mueve ANTES de avanzarlo: así la muestra en la que
        // converge también actualiza los valores derivados.
        let lfo = self.lfo.next(&mut self.noise);
        let s = &mut self.smoothed;
        let pitch_moving =
            !s.pitch_semitones.is_settled() || !s.detune_cents.is_settled() || lfo.pitch_active;
        let phases_moving = !s.phase_offset.is_settled() || !s.stereo_phase.is_settled();
        let pan_moving = !s.pan.is_settled();
        let globals = Globals {
            pitch: s.pitch_semitones.next_sample() + lfo.pitch_semitones,
            detune: s.detune_cents.next_sample(),
            pitch_moving,
            gain: s.volume.next_sample()
                * s.polarity.next_sample()
                * self.voice_gain.next_sample()
                * lfo.tremolo_gain,
            filter_mod_octaves: lfo.filter_octaves,
            sub_level: s.sub_level.next_sample(),
            pulse_duty: (s.pulse_width.next_sample() + lfo.pwm)
                .clamp(MIN_PULSE_DUTY, MAX_PULSE_DUTY),
        };
        let phase_offset = s.phase_offset.next_sample();
        let stereo_phase = s.stereo_phase.next_sample();
        let pan = s.pan.next_sample();
        if phases_moving || self.derived_dirty {
            self.derived.set_phases(phase_offset, stereo_phase);
        }
        if pan_moving || self.derived_dirty {
            self.derived.set_pan(pan);
        }
        if globals.pitch_moving || self.derived_dirty {
            // Un par de `exp2` por muestra para todas las voces (no uno por voz).
            let semis = f64::from(globals.pitch);
            let half_detune = f64::from(globals.detune) / 2.0;
            self.ratios = (
                pitch_ratio(semis, -half_detune),
                pitch_ratio(semis, half_detune),
            );
        }
        self.derived_dirty = false;
        globals
    }

    /// Genera el siguiente frame estéreo (RT-safe). Siempre finito y en `[-1, 1]`.
    pub fn next_frame(&mut self) -> StereoFrame {
        let g = self.advance_globals();
        // Sin voces el motor sigue renderizando mientras haya cola de delay / reverb.
        if !self.is_ringing() {
            return StereoFrame::SILENCE;
        }
        let d = self.derived;
        // PW / PWM (spec 012): formas con pulso construidas en la pila con el ciclo de esta muestra.
        let pulse = Pulse { duty: g.pulse_duty };
        let saw_pulse = SawPulse { duty: g.pulse_duty };
        let shape: &dyn Shape = match self.waveform {
            Waveform::Pulse => &pulse,
            Waveform::SawPulse => &saw_pulse,
            other => other.shape(),
        };
        let ctx = VoiceContext {
            shape,
            offset_l: d.offset_l,
            offset_r: d.offset_r,
            ratio_l: self.ratios.0,
            ratio_r: self.ratios.1,
            pitch_moving: g.pitch_moving,
            filter_mod_octaves: g.filter_mod_octaves,
            sub_level: g.sub_level,
        };
        let (mut l, mut r) = (0.0, 0.0);
        for voice in &mut self.voices {
            let frame = voice.next(&ctx, &mut self.noise);
            l += frame.l;
            r += frame.r;
        }
        let (l, r) = self
            .effects
            .process(l * g.gain * d.gain_l, r * g.gain * d.gain_r);
        StereoFrame::new(limit(l), limit(r)).sanitized()
    }

    /// Rellena `out` con frames (RT-safe).
    pub fn render(&mut self, out: &mut [StereoFrame]) {
        for frame in out {
            *frame = self.next_frame();
        }
    }

    /// `true` mientras suena alguna nota (incluido el release).
    pub fn is_active(&self) -> bool {
        self.voices.iter().any(|v| !v.is_idle())
    }

    /// `true` mientras el motor produce sonido: notas o colas de los efectos.
    pub fn is_ringing(&self) -> bool {
        self.is_active() || self.effects.is_running()
    }

    /// Número de voces sonando (incluidas las que están en release).
    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| !v.is_idle()).count()
    }

    /// Modo de voces actual.
    pub const fn voice_mode(&self) -> VoiceMode {
        self.mode
    }
}

impl crate::instrument::Instrument for Engine {
    type Params = OscillatorParams;

    fn set_params(&mut self, params: &OscillatorParams) {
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

    fn engine() -> Engine {
        Engine::new(SampleRate::for_render(48_000).unwrap(), 1)
    }

    fn on(v: u8) -> NoteEvent {
        NoteEvent::note_on(Note::new(v).unwrap(), 100)
    }

    #[test]
    fn silent_without_notes() {
        let mut e = engine();
        for _ in 0..100 {
            assert_eq!(e.next_frame(), StereoFrame::SILENCE);
        }
        assert!(!e.is_active());
    }

    #[test]
    fn note_on_produces_sound_and_off_releases() {
        let mut e = engine();
        e.handle_event(on(69));
        let mut buf = [StereoFrame::SILENCE; 960];
        e.render(&mut buf);
        assert!(buf.iter().any(|f| f.l.abs() > 0.1));
        e.handle_event(NoteEvent::NoteOff {
            note: Note::new(69).unwrap(),
        });
        let mut tail = [StereoFrame::SILENCE; 2000];
        e.render(&mut tail);
        assert!(!e.is_active());
        assert_eq!(tail[1999], StereoFrame::SILENCE);
    }

    #[test]
    fn release_param_extends_the_tail() {
        let mut e = engine();
        let params = OscillatorParams {
            release_ms: 1_000.0,
            ..OscillatorParams::default()
        };
        e.set_params(&params);
        e.handle_event(on(69));
        let mut buf = [StereoFrame::SILENCE; 960];
        e.render(&mut buf);
        e.handle_event(NoteEvent::NoteOff {
            note: Note::new(69).unwrap(),
        });
        // A los 500 ms todavía suena; al pasar 1 s, silencio.
        let mut tail = vec![StereoFrame::SILENCE; 24_000];
        e.render(&mut tail);
        assert!(e.is_active());
        assert!(tail[23_000..].iter().any(|f| f.l.abs() > 0.05));
        let mut rest = vec![StereoFrame::SILENCE; 24_100];
        e.render(&mut rest);
        assert!(!e.is_active());
    }

    #[test]
    fn attack_param_fades_in() {
        let mut e = engine();
        let params = OscillatorParams {
            attack_ms: 1_000.0,
            waveform: crate::params::Waveform::Square,
            ..OscillatorParams::default()
        };
        e.set_params(&params);
        e.handle_event(on(69));
        // Primeros 10 ms: muy bajo (≈ 1 % del nivel final).
        let mut start = vec![StereoFrame::SILENCE; 480];
        e.render(&mut start);
        assert!(start.iter().all(|f| f.l.abs() < 0.02));
        // Pasado 1 s ya está a pleno nivel.
        let mut rest = vec![StereoFrame::SILENCE; 48_000];
        e.render(&mut rest);
        // Nivel pleno en POLY: volumen 0,8 · pan −3 dB · voz −6 dB ≈ 0,28.
        assert!(rest[47_000..].iter().any(|f| f.l.abs() > 0.25));
    }

    #[test]
    fn decay_and_sustain_shape_the_held_level() {
        let mut e = engine();
        let params = OscillatorParams {
            waveform: crate::params::Waveform::Square,
            decay_ms: 50.0,
            sustain: 0.25,
            ..OscillatorParams::default()
        };
        e.set_params(&params);
        e.handle_event(on(69));
        let mut start = vec![StereoFrame::SILENCE; 480];
        e.render(&mut start);
        let peak_start = start.iter().map(|f| f.l.abs()).fold(0.0, f32::max);
        let mut held = vec![StereoFrame::SILENCE; 9_600];
        e.render(&mut held);
        let peak_held = held[4_800..].iter().map(|f| f.l.abs()).fold(0.0, f32::max);
        assert!(e.is_active());
        // Cuadrada: pico = volumen · ganancia de panorama · envolvente.
        assert!(
            (peak_held / peak_start - 0.25).abs() < 0.05,
            "{peak_start} {peak_held}"
        );
    }

    #[test]
    fn all_notes_off_releases() {
        let mut e = engine();
        e.handle_event(on(60));
        e.handle_event(on(64));
        e.handle_event(NoteEvent::AllNotesOff);
        let mut tail = [StereoFrame::SILENCE; 2000];
        e.render(&mut tail);
        assert!(!e.is_active());
    }

    #[test]
    fn note_off_of_unheld_note_is_ignored() {
        let mut e = engine();
        e.handle_event(on(60));
        e.handle_event(NoteEvent::NoteOff {
            note: Note::new(61).unwrap(),
        });
        let mut buf = vec![StereoFrame::SILENCE; 4000];
        e.render(&mut buf);
        assert!(e.is_active());
    }

    #[test]
    fn pan_law_is_constant_power() {
        for pan in [-1.0, -0.5, 0.0, 0.3, 1.0] {
            let (l, r) = pan_gains(pan);
            assert!((l * l + r * r - 1.0).abs() < 1e-6);
        }
        let (l, r) = pan_gains(-1.0);
        assert!((l - 1.0).abs() < 1e-6 && r.abs() < 1e-6);
    }
}
