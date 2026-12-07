//! Motor de la caja de ritmos: 8 voces, reloj, banco de patrones, mezcla y limitador.
//! Todo lo alcanzable desde [`DrumMachine::render`] es RT (Principio I).

use super::params::{DrumParamId, DrumParams};
use super::sequencer::{Clock, HostClock, HostTransport, step_in_bar};
use super::shared::DrumShared;
use super::track::{PatternIndex, Step, StepIndex, Track, pattern_for_note};
use super::voices::{DrumVoice, Hit};
use crate::constants::{
    DRUM_SEQ_VELOCITY, DRUM_TRACKS, DRUM_VELOCITY_RANGE_DB, MASTER_LIMITER_KNEE, PARAM_SMOOTHING_MS,
};
use crate::engine::pan_gains;
use crate::events::NoteEvent;
use crate::frame::{SampleRate, StereoFrame};
use crate::instrument::Instrument;
use crate::shaper::soft_knee;
use crate::smoother::Smoother;
use std::sync::Arc;

/// Ganancia de un golpe con velocidad `velocity` (1–127): curva en dB con
/// `DRUM_VELOCITY_RANGE_DB` de rango (research R8). Monótona creciente.
pub fn velocity_gain(velocity: u8) -> f32 {
    let v = f32::from(velocity.clamp(1, 127)) / 127.0;
    10f32.powf((v - 1.0) * DRUM_VELOCITY_RANGE_DB / 20.0)
}

/// Limitador suave de la salida: lineal hasta `MASTER_LIMITER_KNEE`, asíntota 1.
fn limit(x: f32) -> f32 {
    soft_knee(x, MASTER_LIMITER_KNEE, 1.0 - MASTER_LIMITER_KNEE)
}

/// Caja de ritmos completa.
#[derive(Debug)]
pub struct DrumMachine {
    sample_rate: SampleRate,
    shared: Arc<DrumShared>,
    voices: [DrumVoice; DRUM_TRACKS],
    params: DrumParams,
    level: [Smoother; DRUM_TRACKS],
    pan: [Smoother; DRUM_TRACKS],
    /// Ganancias L/R del último panorama calculado (se recalculan solo si cambia).
    pan_cache: [(f32, (f32, f32)); DRUM_TRACKS],
    volume: Smoother,
    clock: Clock,
    host_clock: HostClock,
    /// Transporte del anfitrión del bloque actual; `None` = reloj propio.
    host: Option<HostTransport>,
    pattern: PatternIndex,
    pending_pattern: Option<PatternIndex>,
    pattern_param: PatternIndex,
}

impl DrumMachine {
    /// Motor a `sample_rate`; `seed` fija el ruido (determinista). Todas las reservas, aquí.
    pub fn new(sample_rate: SampleRate, seed: u64, shared: Arc<DrumShared>) -> Self {
        let params = DrumParams::default();
        let smoother = |value: f32| Smoother::new(value, PARAM_SMOOTHING_MS, sample_rate);
        let mut machine = Self {
            sample_rate,
            shared,
            voices: Track::ALL.map(|t| DrumVoice::new(t, sample_rate, seed)),
            params,
            level: Track::ALL.map(|t| smoother(params.get(DrumParamId::level(t)))),
            pan: Track::ALL.map(|t| smoother(params.get(DrumParamId::pan(t)))),
            pan_cache: [(0.0, pan_gains(0.0)); DRUM_TRACKS],
            volume: smoother(params.get(DrumParamId::Volume)),
            clock: Clock::new(
                sample_rate,
                params.get(DrumParamId::Tempo),
                params.get(DrumParamId::Swing),
            ),
            host_clock: HostClock::new(sample_rate),
            host: None,
            pattern: PatternIndex::default(),
            pending_pattern: None,
            pattern_param: PatternIndex::default(),
        };
        machine.set_params_immediate(&params);
        machine
    }

    /// Aplica una instantánea de parámetros (con suavizado; RT).
    pub fn set_params(&mut self, params: &DrumParams) {
        self.params = *params;
        for (i, track) in Track::ALL.into_iter().enumerate() {
            let audible = if params.is_audible(track) { 1.0 } else { 0.0 };
            if let Some(s) = self.level.get_mut(i) {
                s.set_target(params.get(DrumParamId::level(track)) * audible);
            }
            if let Some(s) = self.pan.get_mut(i) {
                s.set_target(params.get(DrumParamId::pan(track)));
            }
        }
        self.volume.set_target(params.get(DrumParamId::Volume));
        self.clock.set_tempo_swing(
            params.get(DrumParamId::Tempo),
            params.get(DrumParamId::Swing),
        );
        let pattern = PatternIndex::from_number(params.get(DrumParamId::Pattern) + 1.0);
        if pattern != self.pattern_param {
            self.pattern_param = pattern;
            self.request_pattern(pattern);
        }
    }

    /// Aplica parámetros sin suavizado (render offline, carga de un kit).
    pub fn set_params_immediate(&mut self, params: &DrumParams) {
        self.set_params(params);
        for s in self.level.iter_mut().chain(&mut self.pan) {
            s.settle();
        }
        self.volume.settle();
        if !self.running() {
            self.pattern = self.pattern_param;
            self.pending_pattern = None;
        }
    }

    /// Transporte del anfitrión para el bloque siguiente (plugin, FR-916). Con `None` (el
    /// anfitrión no informa) se usan el TEMPO y el PLAY/STOP propios. RT.
    pub fn set_host_transport(&mut self, transport: Option<HostTransport>) {
        if transport.is_none() && self.host.is_some() {
            self.shared.publish(None, self.pattern);
        }
        self.host = transport;
    }

    fn shared_sample_rate(&self) -> f64 {
        self.sample_rate.as_f64()
    }

    /// `true` si el secuenciador corre (reloj propio o del anfitrión).
    fn running(&self) -> bool {
        if self.host.is_some() {
            self.host_clock.is_running()
        } else {
            self.clock.is_running()
        }
    }

    /// Pide un patrón: parado, inmediato; sonando, al empezar el compás siguiente (FR-911).
    fn request_pattern(&mut self, pattern: PatternIndex) {
        if self.running() {
            self.pending_pattern = Some(pattern);
        } else {
            self.pattern = pattern;
            self.pending_pattern = None;
        }
    }

    /// Dispara `track` con ganancia `gain` (velocidad y acento). El hat cerrado corta al abierto.
    fn trigger(&mut self, track: Track, gain: f32) {
        let hit = Hit::for_track(track, &self.params, gain);
        if track == Track::ClosedHat
            && let Some(open) = self.voices.get_mut(Track::OpenHat.index())
        {
            open.choke();
        }
        if let Some(voice) = self.voices.get_mut(track.index()) {
            voice.trigger(&hit);
        }
    }

    /// Ganancia de un paso del secuenciador (FR-917, research R8).
    fn step_gain(&self, step: Step) -> Option<f32> {
        let base = velocity_gain(DRUM_SEQ_VELOCITY);
        match step {
            Step::Off => None,
            Step::Normal => Some(base),
            Step::Accent => Some(base * (1.0 + self.params.get(DrumParamId::Accent))),
        }
    }

    /// Paso `in_bar` (0..16) del compás: cambio de patrón al empezar el compás y disparos.
    fn on_step(&mut self, in_bar: usize) {
        if in_bar == 0
            && let Some(pattern) = self.pending_pattern.take()
        {
            self.pattern = pattern;
        }
        let Some(index) = StepIndex::new(in_bar) else {
            return;
        };
        if self.params.is_on(DrumParamId::Seq) {
            for track in Track::ALL {
                let value = self.shared.bank.step(self.pattern, track, index);
                if let Some(gain) = self.step_gain(value) {
                    self.trigger(track, gain);
                }
            }
        }
        self.shared.publish(Some(index), self.pattern);
    }

    /// Aplica PLAY/STOP pedido por la GUI al inicio del bloque.
    fn follow_play_request(&mut self) {
        let requested = self.shared.play_requested();
        if requested && !self.clock.is_running() {
            self.clock.start();
        } else if !requested && self.clock.is_running() {
            self.clock.stop();
            self.shared.publish(None, self.pattern);
        }
    }

    /// Mezcla un frame de las 8 voces.
    fn mix_frame(&mut self) -> StereoFrame {
        let (mut l, mut r) = (0.0, 0.0);
        for (((voice, level), pan), cache) in self
            .voices
            .iter_mut()
            .zip(&mut self.level)
            .zip(&mut self.pan)
            .zip(&mut self.pan_cache)
        {
            let gain = level.next_sample();
            let pan = pan.next_sample();
            if voice.is_idle() {
                continue;
            }
            let x = voice.next_sample() * gain;
            if pan.to_bits() != cache.0.to_bits() {
                *cache = (pan, pan_gains(pan));
            }
            let (gl, gr) = cache.1;
            l += x * gl;
            r += x * gr;
        }
        let volume = self.volume.next_sample();
        StereoFrame::new(limit(l * volume), limit(r * volume)).sanitized()
    }

    /// `true` mientras alguna voz suena.
    pub fn is_ringing(&self) -> bool {
        self.voices.iter().any(|v| !v.is_idle())
    }

    /// `true` mientras el secuenciador corre.
    pub fn is_playing(&self) -> bool {
        self.running()
    }

    /// Patrón que suena.
    pub const fn pattern(&self) -> PatternIndex {
        self.pattern
    }

    /// Patrón en espera para el compás siguiente, si hay.
    pub const fn pending_pattern(&self) -> Option<PatternIndex> {
        self.pending_pattern
    }
}

impl Instrument for DrumMachine {
    type Params = DrumParams;

    fn set_params(&mut self, params: &DrumParams) {
        Self::set_params(self, params);
    }

    /// Notas del mapa GM → golpe con su velocidad; notas 12–27 → patrón; el resto, Note Off
    /// incluido, se ignora (FR-920, FR-921, FR-924).
    fn handle_event(&mut self, event: NoteEvent) {
        let NoteEvent::NoteOn { note, velocity } = event else {
            return;
        };
        if let Some(track) = Track::from_gm_note(note) {
            self.trigger(track, velocity_gain(velocity));
        } else if let Some(pattern) = pattern_for_note(note) {
            self.request_pattern(pattern);
        }
    }

    fn render(&mut self, out: &mut [StereoFrame]) {
        if let Some(transport) = self.host {
            let was_running = self.host_clock.is_running();
            let swing = self.params.get(DrumParamId::Swing);
            self.host_clock.begin_block(transport, swing);
            if was_running && !transport.playing {
                self.shared.publish(None, self.pattern);
            }
            for frame in out.iter_mut() {
                if let Some(in_bar) = self.host_clock.tick() {
                    self.on_step(in_bar);
                }
                *frame = self.mix_frame();
            }
            // El anfitrión solo informa al inicio de cada `process`: el siguiente trozo del
            // mismo bloque empieza donde acabó este.
            if transport.playing {
                #[allow(clippy::cast_precision_loss)]
                let frames = out.len() as f64;
                let frames_per_beat = self.shared_sample_rate() * 60.0 / transport.tempo_bpm;
                self.host = Some(HostTransport {
                    position_beats: transport.position_beats + frames / frames_per_beat,
                    ..transport
                });
            }
            return;
        }
        self.follow_play_request();
        for frame in out {
            if let Some(step) = self.clock.tick() {
                self.on_step(step_in_bar(step));
            }
            *frame = self.mix_frame();
        }
    }

    fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| !v.is_idle()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Note;
    use crate::metrics::EngineMetrics;
    use crate::param_store::ParamSource;

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap_or_else(|_| unreachable!())
    }

    fn setup() -> (Arc<DrumShared>, DrumMachine) {
        let shared = Arc::new(DrumShared::new(Arc::new(EngineMetrics::new())));
        let _ = shared.params.set(DrumParamId::Seq, 1.0);
        let mut machine = DrumMachine::new(sr(), 3, Arc::clone(&shared));
        machine.set_params_immediate(&shared.snapshot());
        (shared, machine)
    }

    fn render(machine: &mut DrumMachine, frames: usize) -> Vec<StereoFrame> {
        let mut out = vec![StereoFrame::SILENCE; frames];
        machine.render(&mut out);
        out
    }

    fn peak(frames: &[StereoFrame]) -> f32 {
        frames
            .iter()
            .fold(0.0, |m, f| m.max(f.l.abs()).max(f.r.abs()))
    }

    fn p(i: usize) -> PatternIndex {
        PatternIndex::new(i).unwrap_or_default()
    }

    fn s(i: usize) -> StepIndex {
        StepIndex::new(i).unwrap_or_else(|| unreachable!())
    }

    #[test]
    fn velocity_gain_is_monotonic_with_36_db_range() {
        assert!((velocity_gain(127) - 1.0).abs() < 1e-6);
        let ratio_db = 20.0 * (velocity_gain(127) / velocity_gain(1)).log10();
        assert!((ratio_db - 36.0 * 126.0 / 127.0).abs() < 0.01);
        assert!((1..127).all(|v| velocity_gain(v) < velocity_gain(v + 1)));
    }

    #[test]
    fn plays_the_pattern_from_the_first_frame() {
        let (shared, mut machine) = setup();
        shared.bank.set_step(p(0), Track::Rim, s(0), Step::Normal);
        shared.request_play(true);
        let out = render(&mut machine, 64);
        assert!(peak(&out) > 0.01, "el paso 0 suena en el primer bloque");
        assert_eq!(shared.now_step(), Some(s(0)));
        shared.request_play(false);
        render(&mut machine, 64);
        assert_eq!(shared.now_step(), None);
    }

    #[test]
    fn seq_off_fires_nothing_but_midi_still_sounds() {
        let (shared, mut machine) = setup();
        shared.bank.set_step(p(0), Track::Kick, s(0), Step::Normal);
        let _ = shared.params.set(DrumParamId::Seq, 0.0);
        machine.set_params(&shared.snapshot());
        shared.request_play(true);
        assert!(peak(&render(&mut machine, 4_800)) < 1e-6);
        machine.handle_event(NoteEvent::note_on(
            Note::new(36).unwrap_or(Note::LOWEST),
            100,
        ));
        assert!(peak(&render(&mut machine, 4_800)) > 0.01);
    }

    #[test]
    fn muted_tracks_are_silent() {
        let (shared, mut machine) = setup();
        let _ = shared.params.set(DrumParamId::mute(Track::Kick), 1.0);
        machine.set_params_immediate(&shared.snapshot());
        machine.handle_event(NoteEvent::note_on(
            Note::new(36).unwrap_or(Note::LOWEST),
            127,
        ));
        assert!(peak(&render(&mut machine, 4_800)) < 1e-6);
    }

    fn hit(machine: &mut DrumMachine, track: Track, velocity: u8) {
        let note = Note::new(track.gm_note()).unwrap_or(Note::LOWEST);
        machine.handle_event(NoteEvent::note_on(note, velocity));
    }

    fn left(frames: &[StereoFrame]) -> Vec<f32> {
        frames.iter().map(|f| f.l).collect()
    }

    /// Frecuencia dominante por cruces ascendentes por cero.
    fn crossings(samples: &[f32]) -> usize {
        samples
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count()
    }

    /// Frames hasta que la señal queda 60 dB por debajo de su pico.
    fn ring_time(samples: &[f32]) -> usize {
        let peak = samples.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
        samples
            .iter()
            .rposition(|x| x.abs() > peak * 1e-3)
            .unwrap_or(0)
    }

    fn render_hit(params: &[(DrumParamId, f32)], track: Track, frames: usize) -> Vec<f32> {
        let (shared, mut machine) = setup();
        for (id, value) in params {
            let _ = shared.params.set(*id, *value);
        }
        machine.set_params_immediate(&shared.snapshot());
        hit(&mut machine, track, 127);
        left(&render(&mut machine, frames))
    }

    #[test]
    fn tune_raises_the_pitch() {
        let cases = [
            (Track::Kick, DrumParamId::KickTune, 40.0, 100.0),
            (Track::Snare, DrumParamId::SnareTune, 120.0, 350.0),
            (Track::LowTom, DrumParamId::LowTomTune, 70.0, 200.0),
            (Track::Rim, DrumParamId::RimTune, 250.0, 1_000.0),
        ];
        for (track, param, low, high) in cases {
            let mut quiet = vec![(DrumParamId::SnareSnappy, 0.0)];
            quiet.push((param, low));
            let low_sig = render_hit(&quiet, track, 9_600);
            quiet.pop();
            quiet.push((param, high));
            let high_sig = render_hit(&quiet, track, 9_600);
            assert!(crossings(&high_sig) > crossings(&low_sig), "{track:?}");
        }
    }

    #[test]
    fn decay_lengthens_every_track() {
        for track in Track::ALL {
            let decay = DrumParamId::sound(track)
                .iter()
                .copied()
                .find(|id| id.spec().name == "DECAY")
                .unwrap_or(DrumParamId::KickDecay);
            let spec = decay.spec();
            let short = render_hit(&[(decay, spec.min * 2.0)], track, 96_000);
            let long = render_hit(&[(decay, spec.max / 2.0)], track, 96_000);
            assert!(ring_time(&long) > ring_time(&short), "{track:?}");
        }
    }

    #[test]
    fn moving_level_and_pan_mid_hit_has_no_zipper() {
        let (shared, mut machine) = setup();
        let _ = shared.params.set(DrumParamId::KickDecay, 2_000.0);
        machine.set_params_immediate(&shared.snapshot());
        hit(&mut machine, Track::Kick, 127);
        let steady = left(&render(&mut machine, 4_800));
        let base_jump = steady
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        let _ = shared.params.set(DrumParamId::level(Track::Kick), 0.1);
        let _ = shared.params.set(DrumParamId::pan(Track::Kick), -1.0);
        machine.set_params(&shared.snapshot());
        let mut moved = vec![steady.last().copied().unwrap_or(0.0)];
        moved.extend(left(&render(&mut machine, 4_800)));
        let jump = moved
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(jump <= base_jump * 1.1, "salto {jump} frente a {base_jump}");
    }

    #[test]
    fn closed_hat_chokes_the_open_hat() {
        let (shared, mut machine) = setup();
        let _ = shared.params.set(DrumParamId::OpenHatDecay, 2_000.0);
        machine.set_params_immediate(&shared.snapshot());
        hit(&mut machine, Track::OpenHat, 127);
        render(&mut machine, 2_400);
        let _ = shared.params.set(DrumParamId::mute(Track::ClosedHat), 1.0);
        machine.set_params_immediate(&shared.snapshot());
        hit(&mut machine, Track::ClosedHat, 127);
        let declick =
            usize::try_from(sr().samples_for_ms(crate::constants::DRUM_DECLICK_MS)).unwrap_or(0);
        render(&mut machine, declick + 1);
        let after = render(&mut machine, 480);
        assert!(
            peak(&after) < 1e-6,
            "el abierto ya no suena: {}",
            peak(&after)
        );
    }

    #[test]
    fn accent_is_louder_only_with_accent_amount() {
        let measure = |step: Step, accent: f32| {
            let (shared, mut machine) = setup();
            let _ = shared.params.set(DrumParamId::Accent, accent);
            let _ = shared.params.set(DrumParamId::Volume, 0.2);
            machine.set_params_immediate(&shared.snapshot());
            shared.bank.set_step(p(0), Track::Snare, s(0), step);
            shared.request_play(true);
            peak(&render(&mut machine, 4_800))
        };
        assert!(measure(Step::Accent, 1.0) > measure(Step::Normal, 1.0) * 1.5);
        assert!((measure(Step::Accent, 0.0) - measure(Step::Normal, 0.0)).abs() < 1e-6);
    }

    #[test]
    fn peak_grows_with_velocity_on_every_track() {
        for track in Track::ALL {
            let mut last = 0.0;
            for velocity in [1, 32, 64, 100, 127] {
                let (shared, mut machine) = setup();
                let _ = shared.params.set(DrumParamId::Volume, 0.2);
                machine.set_params_immediate(&shared.snapshot());
                hit(&mut machine, track, velocity);
                let level = peak(&render(&mut machine, 4_800));
                assert!(level > last, "{track:?} v{velocity}: {level} ≤ {last}");
                last = level;
            }
        }
    }

    #[test]
    fn velocity_zero_and_note_off_do_nothing() {
        let (_shared, mut machine) = setup();
        hit(&mut machine, Track::Kick, 0);
        assert!(peak(&render(&mut machine, 4_800)) < 1e-6);
        hit(&mut machine, Track::Kick, 100);
        render(&mut machine, 100);
        let note = Note::new(36).unwrap_or(Note::LOWEST);
        machine.handle_event(NoteEvent::NoteOff { note });
        machine.handle_event(NoteEvent::AllNotesOff);
        assert!(
            peak(&render(&mut machine, 480)) > 0.01,
            "Note Off no corta el golpe"
        );
    }

    #[test]
    fn everything_at_full_blast_stays_in_range() {
        let (shared, mut machine) = setup();
        let _ = shared.params.set(DrumParamId::Accent, 1.0);
        let _ = shared.params.set(DrumParamId::Volume, 1.0);
        for track in Track::ALL {
            let _ = shared.params.set(DrumParamId::level(track), 1.0);
            shared.bank.set_step(p(0), track, s(0), Step::Accent);
        }
        machine.set_params_immediate(&shared.snapshot());
        shared.request_play(true);
        for track in Track::ALL {
            hit(&mut machine, track, 127);
        }
        let out = render(&mut machine, 9_600);
        assert!(out.iter().all(|f| f.l.abs() <= 1.0 && f.r.abs() <= 1.0));
    }

    #[test]
    fn notes_outside_the_maps_are_ignored() {
        let (_shared, mut machine) = setup();
        for value in [0, 11, 28, 35, 40, 60, 127] {
            machine.handle_event(NoteEvent::note_on(
                Note::new(value).unwrap_or(Note::LOWEST),
                127,
            ));
        }
        assert!(peak(&render(&mut machine, 4_800)) < 1e-6);
        assert_eq!(machine.pattern(), p(0));
    }

    fn select(machine: &mut DrumMachine, shared: &DrumShared, number: f32) {
        let _ = shared.params.set(DrumParamId::Pattern, number - 1.0);
        machine.set_params(&shared.snapshot());
    }

    #[test]
    fn pattern_change_is_immediate_when_stopped() {
        let (shared, mut machine) = setup();
        select(&mut machine, &shared, 3.0);
        assert_eq!(machine.pattern(), p(2));
        hit(&mut machine, Track::Kick, 1);
        machine.handle_event(NoteEvent::note_on(Note::new(16).unwrap_or(Note::LOWEST), 1));
        assert_eq!(machine.pattern(), p(4), "nota 16 = patrón 5");
    }

    #[test]
    fn pattern_change_waits_for_the_next_bar_and_the_last_request_wins() {
        let (shared, mut machine) = setup();
        shared.request_play(true);
        render(&mut machine, 6_000 * 3);
        machine.handle_event(NoteEvent::note_on(
            Note::new(13).unwrap_or(Note::LOWEST),
            90,
        ));
        assert_eq!(machine.pending_pattern(), Some(p(1)));
        select(&mut machine, &shared, 4.0);
        assert_eq!(machine.pattern(), p(0), "sigue el patrón 1 hasta el compás");
        render(&mut machine, 6_000 * 13 - 1);
        assert_eq!(machine.pattern(), p(0));
        render(&mut machine, 2);
        assert_eq!(
            machine.pattern(),
            p(3),
            "gana la última petición (automatización)"
        );
        assert_eq!(shared.now_pattern(), p(3));
    }

    #[test]
    fn note_13_mid_bar_switches_on_the_next_bar() {
        let (shared, mut machine) = setup();
        shared.bank.set_step(p(1), Track::Rim, s(0), Step::Normal);
        shared.request_play(true);
        render(&mut machine, 6_000 * 8);
        machine.handle_event(NoteEvent::note_on(
            Note::new(13).unwrap_or(Note::LOWEST),
            64,
        ));
        assert!(
            peak(&render(&mut machine, 6_000 * 8 - 10)) < 1e-6,
            "patrón 1 vacío"
        );
        assert!(
            peak(&render(&mut machine, 2_000)) > 0.01,
            "el patrón 2 suena en el compás"
        );
    }

    fn host_at(position: f64, playing: bool) -> Option<HostTransport> {
        HostTransport::new(120.0, position, (position / 4.0).floor() * 4.0, playing)
    }

    #[test]
    fn follows_the_host_transport_and_seq() {
        let (shared, mut machine) = setup();
        shared.bank.set_step(p(0), Track::Rim, s(0), Step::Normal);
        machine.set_host_transport(host_at(4.0, false));
        assert!(
            peak(&render(&mut machine, 4_800)) < 1e-6,
            "anfitrión parado"
        );
        machine.set_host_transport(host_at(4.0, true));
        assert!(
            peak(&render(&mut machine, 4_800)) > 0.01,
            "compás 2, paso 1"
        );
        assert_eq!(shared.now_step(), Some(s(0)));
        let _ = shared.params.set(DrumParamId::Seq, 0.0);
        machine.set_params(&shared.snapshot());
        render(&mut machine, 96_000);
        machine.set_host_transport(host_at(8.0, true));
        assert!(peak(&render(&mut machine, 4_800)) < 1e-6, "SEQ apagado");
        hit(&mut machine, Track::Kick, 100);
        assert!(
            peak(&render(&mut machine, 4_800)) > 0.01,
            "MIDI sigue sonando"
        );
        machine.set_host_transport(host_at(8.0, false));
        render(&mut machine, 64);
        assert_eq!(shared.now_step(), None);
    }

    #[test]
    fn host_position_advances_between_chunks_of_one_block() {
        let (shared, mut machine) = setup();
        for step in [0, 4, 8, 12] {
            shared
                .bank
                .set_step(p(0), Track::Rim, s(step), Step::Normal);
        }
        machine.set_host_transport(host_at(0.0, true));
        let mut onsets = 0;
        let mut silent = true;
        for _ in 0..(96_000 / 64) {
            let chunk = render(&mut machine, 64);
            let loud = peak(&chunk) > 0.01;
            if loud && silent {
                onsets += 1;
            }
            silent = !loud;
        }
        assert_eq!(
            onsets, 4,
            "un golpe por negra en un compás, sin repetir el primero"
        );
    }
}
