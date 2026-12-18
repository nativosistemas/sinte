//! Motor del estudio: 8 ranuras (cada una con un `Engine` y un `DrumMachine` ya creados), la
//! canción compilada, el transporte, la grabación, la mezcla y el metrónomo. Todo lo alcanzable
//! desde [`StudioEngine::render`] y [`StudioEngine::handle_event`] es RT (Principio I): los
//! búferes son arrays fijos y la canción vieja se devuelve a la GUI para soltarla allí.

use super::arrangement::TrackIndex;
use super::automation::value_at;
use super::metronome::Metronome;
use super::params::{StudioParamId, StudioParams};
use super::recorder::{RecorderMessage, RecorderProducer};
use super::shared::{StudioShared, TrackKind};
use super::song::{Song, SongEvent, SongReceiver};
use super::transport::Transport;
use crate::constants::{
    BEATS_PER_BAR, MASTER_LIMITER_KNEE, PARAM_SMOOTHING_MS, SINGER_LOOKAHEAD_MS, STUDIO_MAX_TICKS,
    TICKS_PER_BAR, TICKS_PER_BEAT,
};
use crate::drums::{DrumMachine, HostTransport};
use crate::engine::{Engine, pan_gains};
use crate::events::{Note, NoteEvent};
use crate::frame::{SampleRate, StereoFrame};
use crate::instrument::Instrument;
use crate::param_store::ParamSource;
use crate::sampler::{SampleBuffer, SampleLink, Sampler};
use crate::shaper::soft_knee;
use crate::singer::{BankSender, LyricSender, Singer, SungNote, VoiceBank, lyric_link};
use crate::smoother::Smoother;
use std::f32::consts::SQRT_2;
use std::sync::Arc;

/// Negras por compás como `f64` (4 es exacto).
#[allow(clippy::cast_precision_loss)]
const BEATS_PER_BAR_F64: f64 = BEATS_PER_BAR as f64;

/// Frames máximos de un trozo interno (búfer de cada ranura, en pila del motor).
pub const STUDIO_BLOCK_FRAMES: usize = 64;

/// Conjunto de 128 notas (un bit por nota).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct NoteSet(u128);

impl NoteSet {
    fn insert(&mut self, note: Note) {
        self.0 |= 1u128 << note.value();
    }

    fn remove(&mut self, note: Note) {
        self.0 &= !(1u128 << note.value());
    }

    fn track(&mut self, event: NoteEvent) {
        match event {
            NoteEvent::NoteOn { note, .. } => self.insert(note),
            NoteEvent::NoteOff { note } => self.remove(note),
            NoteEvent::AllNotesOff => self.0 = 0,
        }
    }

    /// Vacía el conjunto devolviendo sus notas (RT: sin reservas).
    fn drain(&mut self) -> impl Iterator<Item = Note> {
        let bits = std::mem::take(&mut self.0);
        (0..=Note::MAX)
            .filter(move |n| bits & (1u128 << n) != 0)
            .filter_map(Note::new)
    }
}

/// Limitador suave de la salida, el mismo de los instrumentos.
fn limit(x: f32) -> f32 {
    soft_knee(x, MASTER_LIMITER_KNEE, 1.0 - MASTER_LIMITER_KNEE)
}

/// Ganancias de panorama de potencia constante con 0 dB en el centro.
fn balance(pan: f32) -> (f32, f32) {
    let (l, r) = pan_gains(pan);
    (l * SQRT_2, r * SQRT_2)
}

/// Una pista del motor.
#[derive(Debug)]
struct Slot {
    track: TrackIndex,
    kind: Option<TrackKind>,
    synth: Engine,
    drums: DrumMachine,
    sampler: Sampler,
    /// Extremo no-RT de las colas del sampler, hasta que lo recoge su `SampleLoader`.
    sample_link: Option<SampleLink>,
    /// Voz (spec 022) y el extremo no-RT de su letra en vivo, hasta que lo recoge la GUI.
    singer: Singer,
    lyric_sender: Option<LyricSender>,
    /// Próximo evento de la canción que falta agendar en la voz (research R8).
    agenda: usize,
    /// Tempo con el que se agendó: si cambia, la agenda se rehace.
    agenda_bpm: f32,
    /// Ventana de agenda de la voz en frames.
    lookahead: u64,
    /// Próximo evento de la canción.
    cursor: usize,
    /// Notas sonando desde la canción y desde la entrada en vivo.
    from_song: NoteSet,
    live: NoteSet,
    volume: Smoother,
    pan: Smoother,
    pan_cache: (f32, (f32, f32)),
    buffer: [StereoFrame; STUDIO_BLOCK_FRAMES],
    peak: StereoFrame,
}

impl Slot {
    fn new(track: TrackIndex, sample_rate: SampleRate, seed: u64, shared: &StudioShared) -> Self {
        let seed = seed ^ u64::try_from(track.get()).unwrap_or(0);
        let smoother = |v: f32| Smoother::new(v, PARAM_SMOOTHING_MS, sample_rate);
        let drums = Arc::clone(&shared.slot(track).drums);
        let (sampler, sample_link) =
            Sampler::new(sample_rate, Arc::clone(&shared.slot(track).sampler));
        let (lyric_sender, lyrics) = lyric_link();
        let singer = Singer::new(sample_rate, Arc::clone(&shared.slot(track).singer), lyrics);
        Self {
            track,
            kind: None,
            synth: Engine::new(sample_rate, seed),
            drums: DrumMachine::new(sample_rate, seed, drums),
            sampler,
            sample_link: Some(sample_link),
            singer,
            lyric_sender: Some(lyric_sender),
            agenda: 0,
            agenda_bpm: 0.0,
            lookahead: u64::from(sample_rate.samples_for_ms(SINGER_LOOKAHEAD_MS)),
            cursor: 0,
            from_song: NoteSet::default(),
            live: NoteSet::default(),
            volume: smoother(1.0),
            pan: smoother(0.0),
            pan_cache: (0.0, balance(0.0)),
            buffer: [StereoFrame::SILENCE; STUDIO_BLOCK_FRAMES],
            peak: StereoFrame::SILENCE,
        }
    }

    fn handle(&mut self, event: NoteEvent) {
        match self.kind {
            Some(TrackKind::Sinte) => self.synth.handle_event(event),
            Some(TrackKind::Drums) => Instrument::handle_event(&mut self.drums, event),
            Some(TrackKind::Sampler) => self.sampler.handle_event(event),
            Some(TrackKind::Singer) => self.singer.handle_event(event),
            None => {}
        }
    }

    /// Suelta las notas que sonaban desde la canción (al parar, buscar o cambiar de canción).
    fn release_song_notes(&mut self) {
        if self.kind == Some(TrackKind::Singer) {
            self.singer.clear_schedule();
        }
        let mut notes = std::mem::take(&mut self.from_song);
        for note in notes.drain() {
            self.handle(NoteEvent::NoteOff { note });
        }
    }

    /// Suelta las notas tocadas en vivo (al cambiar de pista seleccionada).
    fn release_live_notes(&mut self) {
        let mut notes = std::mem::take(&mut self.live);
        for note in notes.drain() {
            self.handle(NoteEvent::NoteOff { note });
        }
    }

    fn apply_params(&mut self, shared: &StudioShared, immediate: bool) {
        let slot = shared.slot(self.track);
        match self.kind {
            Some(TrackKind::Sinte) if immediate => {
                self.synth.set_params_immediate(&slot.synth.snapshot());
            }
            Some(TrackKind::Sinte) => self.synth.set_params(&slot.synth.snapshot()),
            Some(TrackKind::Drums) if immediate => {
                self.drums.set_params_immediate(&slot.drums.snapshot());
            }
            Some(TrackKind::Drums) => self.drums.set_params(&slot.drums.snapshot()),
            Some(TrackKind::Sampler) if immediate => {
                self.sampler.set_params_immediate(&slot.sampler.snapshot());
            }
            Some(TrackKind::Sampler) => self.sampler.set_params(&slot.sampler.snapshot()),
            Some(TrackKind::Singer) if immediate => {
                self.singer.set_params_immediate(&slot.singer.snapshot());
            }
            Some(TrackKind::Singer) => self.singer.set_params(&slot.singer.snapshot()),
            None => {}
        }
    }

    /// Cambio de tipo: el motor anterior suelta todo y el nuevo toma su sonido sin suavizado.
    fn change_kind(&mut self, kind: Option<TrackKind>, shared: &StudioShared) {
        self.handle(NoteEvent::AllNotesOff);
        self.from_song = NoteSet::default();
        self.live = NoteSet::default();
        self.kind = kind;
        self.apply_params(shared, true);
    }

    fn set_mix(&mut self, params: &StudioParams) {
        let audible = if params.is_audible(self.track) {
            1.0
        } else {
            0.0
        };
        self.volume
            .set_target(params.get(StudioParamId::volume(self.track)) * audible);
        self.pan
            .set_target(params.get(StudioParamId::pan(self.track)));
    }

    /// Dispara los eventos de la canción que tocan ya.
    fn fire_due(&mut self, events: &[SongEvent], transport: &Transport) {
        while let Some(event) = events.get(self.cursor) {
            if transport.frames_until(event.tick) > 0 {
                break;
            }
            self.cursor += 1;
            // La voz ya recibió sus eventos por la agenda (`schedule_ahead`).
            if self.kind.is_some() && self.kind != Some(TrackKind::Singer) {
                self.handle(event.event);
                self.from_song.track(event.event);
            }
        }
    }

    /// Agenda en la voz los eventos de la canción que caen dentro de la ventana (research R8):
    /// las consonantes de ataque pueden empezar antes del tiempo de su nota. RT.
    fn schedule_ahead(&mut self, song: &Song, transport: &Transport) {
        if self.kind != Some(TrackKind::Singer) {
            return;
        }
        if transport.bpm().to_bits() != self.agenda_bpm.to_bits() {
            // Con otro tempo los frames agendados ya no valen: se rehace desde aquí.
            self.singer.clear_schedule();
            self.agenda = self.cursor;
            self.agenda_bpm = transport.bpm();
        }
        let events = song.track(self.track);
        self.agenda = self.agenda.max(self.cursor);
        while let Some(event) = events.get(self.agenda) {
            let due = transport.frames_until(event.tick);
            if due > self.lookahead {
                break;
            }
            let due = u32::try_from(due).unwrap_or(u32::MAX);
            match event.event {
                NoteEvent::NoteOn { note, velocity } if velocity > 0 => self.singer.schedule(
                    SungNote {
                        note,
                        velocity,
                        syllable: song.syllable_at(self.track, self.agenda),
                    },
                    due,
                ),
                NoteEvent::NoteOn { note, .. } | NoteEvent::NoteOff { note } => {
                    self.singer.schedule_off(note, due);
                }
                NoteEvent::AllNotesOff => self.singer.clear_schedule(),
            }
            self.agenda += 1;
        }
    }

    fn frames_to_next(&self, events: &[SongEvent], transport: &Transport) -> u64 {
        events
            .get(self.cursor)
            .map_or(u64::MAX, |e| transport.frames_until(e.tick))
    }

    fn render(&mut self, len: usize, transport: &Transport) {
        let Some(buffer) = self.buffer.get_mut(..len) else {
            return;
        };
        match self.kind {
            Some(TrackKind::Sinte) => self.synth.render(buffer),
            Some(TrackKind::Drums) => {
                let beats = transport.beats();
                let bar = (beats / BEATS_PER_BAR_F64).floor() * BEATS_PER_BAR_F64;
                let host = HostTransport::new(
                    f64::from(transport.bpm()),
                    beats,
                    bar,
                    transport.is_playing(),
                );
                self.drums.set_host_transport(host);
                Instrument::render(&mut self.drums, buffer);
            }
            Some(TrackKind::Sampler) => self.sampler.render(buffer),
            Some(TrackKind::Singer) => self.singer.render(buffer),
            None => buffer.fill(StereoFrame::SILENCE),
        }
    }

    /// Suma la ranura (con su volumen y panorama) sobre `out`.
    fn mix_into(&mut self, out: &mut [StereoFrame]) {
        for (dst, src) in out.iter_mut().zip(self.buffer.iter()) {
            let volume = self.volume.next_sample();
            let pan = self.pan.next_sample();
            if pan.to_bits() != self.pan_cache.0.to_bits() {
                self.pan_cache = (pan, balance(pan));
            }
            let (gl, gr) = self.pan_cache.1;
            let (l, r) = (src.l * volume * gl, src.r * volume * gr);
            self.peak.l = self.peak.l.max(l.abs());
            self.peak.r = self.peak.r.max(r.abs());
            dst.l += l;
            dst.r += r;
        }
    }

    fn active_voices(&self) -> usize {
        match self.kind {
            Some(TrackKind::Sinte) => self.synth.active_voices(),
            Some(TrackKind::Drums) => Instrument::active_voices(&self.drums),
            Some(TrackKind::Sampler) => self.sampler.active_voices(),
            Some(TrackKind::Singer) => self.singer.active_voices(),
            None => 0,
        }
    }
}

/// Motor completo del estudio.
#[derive(Debug)]
pub struct StudioEngine {
    shared: Arc<StudioShared>,
    songs: SongReceiver,
    song: Box<Song>,
    recorder: Option<RecorderProducer>,
    /// Una ranura por pista (`STUDIO_MAX_TRACKS`). En el montón: cada una lleva un motor de
    /// Osc, uno de Drums y uno de Sampler, y en un build de depuración las copias de un arreglo en
    /// la pila agotaban la pila de 1 MB del hilo principal de Windows.
    slots: Box<[Slot]>,
    params: StudioParams,
    master: Smoother,
    transport: Transport,
    recording: bool,
    selected: Option<TrackIndex>,
    metronome: Metronome,
    metronome_live: bool,
    next_click: u64,
    /// El transporte acaba de arrancar: la automatización entra sin suavizado.
    just_started: bool,
}

/// Primera negra `≥ tick`.
const fn beat_ceil(tick: u64) -> u64 {
    tick.div_ceil(TICKS_PER_BEAT) * TICKS_PER_BEAT
}

impl StudioEngine {
    /// Motor a `sample_rate`. `seed` fija el ruido (ranura `i`: `seed ^ i`); `recorder` es la cola
    /// de grabación (`None` en el render). Todas las reservas ocurren aquí.
    pub fn new(
        sample_rate: SampleRate,
        seed: u64,
        shared: Arc<StudioShared>,
        songs: SongReceiver,
        recorder: Option<RecorderProducer>,
    ) -> Self {
        let params = shared.snapshot();
        let slots = TrackIndex::all()
            .map(|track| Slot::new(track, sample_rate, seed, &shared))
            .collect();
        let mut engine = Self {
            shared,
            songs,
            song: Box::new(Song::default()),
            recorder,
            slots,
            params,
            master: Smoother::new(
                params.get(StudioParamId::MASTER_VOLUME),
                PARAM_SMOOTHING_MS,
                sample_rate,
            ),
            transport: Transport::new(sample_rate, params.tempo()),
            recording: false,
            selected: None,
            metronome: Metronome::new(sample_rate),
            metronome_live: true,
            next_click: 0,
            just_started: false,
        };
        engine.set_params_immediate(&params);
        engine
    }

    /// Entrega el extremo no-RT de las colas del sampler de `track` (una sola vez, para su
    /// `SampleLoader`). No-RT.
    pub fn take_sample_link(&mut self, track: TrackIndex) -> Option<SampleLink> {
        self.slots.get_mut(track.get())?.sample_link.take()
    }

    /// Entrega el extremo no-RT de la letra en vivo de la voz de `track` (una sola vez, para la
    /// GUI). No-RT.
    pub fn take_lyric_sender(&mut self, track: TrackIndex) -> Option<LyricSender> {
        self.slots.get_mut(track.get())?.lyric_sender.take()
    }

    /// Entrega el extremo no-RT de la cola de bancos de la voz de `track` (spec 023; una sola
    /// vez, para el cargador de bancos). No-RT.
    pub fn take_bank_sender(&mut self, track: TrackIndex) -> Option<BankSender> {
        self.slots.get_mut(track.get())?.singer.take_bank_sender()
    }

    /// Fija el banco de la voz de `track` sin pasar por la cola (render offline). No-RT.
    pub fn set_bank_immediate(&mut self, track: TrackIndex, bank: Option<Arc<VoiceBank>>) {
        if let Some(slot) = self.slots.get_mut(track.get()) {
            slot.singer.set_bank_immediate(bank);
        }
    }

    /// Fija el sample del sampler de `track` sin pasar por la cola (render offline y al crear
    /// el motor). No-RT: puede soltar el sample anterior.
    pub fn set_sample_immediate(
        &mut self,
        track: TrackIndex,
        buffer: Option<Arc<SampleBuffer>>,
        id: u64,
    ) {
        if let Some(slot) = self.slots.get_mut(track.get()) {
            slot.sampler.set_sample_immediate(buffer, id);
        }
    }

    /// Activa o no el clic del metrónomo (el render lo desactiva: FR-1026).
    pub fn set_metronome_enabled(&mut self, live: bool) {
        self.metronome_live = live;
    }

    /// Aplica parámetros sin suavizado (render offline, abrir un proyecto).
    pub fn set_params_immediate(&mut self, params: &StudioParams) {
        self.set_params(params);
        let shared = Arc::clone(&self.shared);
        for slot in &mut self.slots {
            slot.apply_params(&shared, true);
            slot.volume.settle();
            slot.pan.settle();
        }
        self.master.settle();
    }

    /// Aplica una instantánea de parámetros (RT).
    pub fn set_params(&mut self, params: &StudioParams) {
        self.params = *params;
        self.master
            .set_target(params.get(StudioParamId::MASTER_VOLUME));
        self.transport.set_tempo(params.tempo());
        let shared = Arc::clone(&self.shared);
        let position = self.transport.tick();
        for slot in &mut self.slots {
            let kind = shared.slot(slot.track).kind();
            if kind != slot.kind {
                slot.change_kind(kind, &shared);
                slot.cursor = self.song.first_at_or_after(slot.track, position);
                slot.agenda = slot.cursor;
            }
            slot.apply_params(&shared, false);
            slot.set_mix(params);
        }
        self.follow_selection();
    }

    /// Cambio de pista seleccionada: la anterior suelta lo tocado en vivo; si se graba, la toma
    /// pasa a la nueva pista.
    fn follow_selection(&mut self) {
        let selected = self.shared.selected();
        if selected == self.selected {
            return;
        }
        if let Some(slot) = self.selected.and_then(|t| self.slots.get_mut(t.get())) {
            slot.release_live_notes();
        }
        self.selected = selected;
        if self.recording {
            let tick = self.transport.tick();
            self.record(RecorderMessage::Stopped { tick });
            self.recording = false;
        }
    }

    fn record(&mut self, message: RecorderMessage) {
        if let Some(recorder) = &mut self.recorder {
            recorder.push(message);
        }
    }

    /// Posición actual (ticks).
    pub fn position(&self) -> u64 {
        self.transport.tick()
    }

    /// `true` mientras el transporte corre.
    pub const fn is_playing(&self) -> bool {
        self.transport.is_playing()
    }

    /// `true` mientras graba.
    pub const fn is_recording(&self) -> bool {
        self.recording
    }

    /// `true` mientras alguna pista suena.
    pub fn is_ringing(&self) -> bool {
        self.slots.iter().any(|s| match s.kind {
            Some(TrackKind::Sinte) => s.synth.is_ringing(),
            Some(TrackKind::Drums) => s.drums.is_ringing(),
            Some(TrackKind::Sampler) => s.sampler.is_ringing(),
            Some(TrackKind::Singer) => s.singer.is_ringing(),
            None => false,
        })
    }

    fn seek(&mut self, tick: u64) {
        for slot in &mut self.slots {
            slot.release_song_notes();
            slot.cursor = self.song.first_at_or_after(slot.track, tick);
            slot.agenda = slot.cursor;
        }
        self.next_click = beat_ceil(tick);
    }

    /// Aplica la automatización en la posición actual (spec 011): escribe cada valor en su
    /// parámetro salvo que el usuario lo esté arrastrando, y relee los parámetros. RT: atómicos y
    /// búsqueda binaria, sin reservas.
    fn apply_automation(&mut self) {
        if !self.transport.is_playing() || self.song.lanes().is_empty() {
            self.just_started = false;
            return;
        }
        let tick = self.transport.tick();
        let shared = Arc::clone(&self.shared);
        for lane in self.song.lanes() {
            let fits = shared
                .slot(lane.track)
                .kind()
                .is_some_and(|kind| lane.target.fits(kind));
            if !fits || lane.target.is_editing(&shared, lane.track) {
                continue;
            }
            if let Some(value) = value_at(&lane.points, tick) {
                lane.target.set(&shared, lane.track, value);
            }
        }
        let params = shared.snapshot();
        if std::mem::take(&mut self.just_started) {
            self.set_params_immediate(&params);
        } else {
            self.set_params(&params);
        }
    }

    fn follow_song(&mut self) {
        if self.songs.swap_into(&mut self.song) {
            let tick = self.transport.tick();
            self.seek(tick);
        }
    }

    fn follow_transport(&mut self) {
        if let Some(tick) = self.shared.take_locate() {
            let tick = tick.min(STUDIO_MAX_TICKS);
            self.transport.locate(tick);
            self.seek(tick);
        }
        let want_play = self.shared.play_requested();
        if want_play && !self.transport.is_playing() {
            let tick = self.transport.tick();
            self.transport.start(tick);
            self.seek(tick);
            self.just_started = true;
        } else if !want_play && self.transport.is_playing() {
            self.transport.stop();
            let tick = self.transport.tick();
            self.seek(tick);
        }
        self.follow_record();
    }

    fn follow_record(&mut self) {
        let want = self.shared.record_requested() && self.transport.is_playing();
        let track = self.selected.filter(|t| {
            self.slots
                .get(t.get())
                .is_some_and(|slot| slot.kind.is_some())
        });
        let tick = self.transport.tick();
        match (want, track, self.recording) {
            (true, Some(track), false) => {
                self.record(RecorderMessage::Started { track, tick });
                self.recording = true;
            }
            (false, _, true) | (true, None, true) => {
                self.record(RecorderMessage::Stopped { tick });
                self.recording = false;
            }
            _ => {}
        }
    }

    /// Dispara todo lo que toca en el frame actual: eventos de la canción y clic.
    fn fire_due(&mut self) {
        if !self.transport.is_playing() {
            return;
        }
        for slot in &mut self.slots {
            slot.schedule_ahead(&self.song, &self.transport);
            slot.fire_due(self.song.track(slot.track), &self.transport);
        }
        while self.transport.frames_until(self.next_click) == 0 {
            let enabled = self.metronome_live && self.params.is_on(StudioParamId::METRONOME);
            if enabled {
                self.metronome
                    .trigger(self.next_click.is_multiple_of(TICKS_PER_BAR));
            }
            self.next_click += TICKS_PER_BEAT;
        }
    }

    fn frames_to_next(&self) -> u64 {
        if !self.transport.is_playing() {
            return u64::MAX;
        }
        let click = self.transport.frames_until(self.next_click);
        self.slots
            .iter()
            .map(|s| s.frames_to_next(self.song.track(s.track), &self.transport))
            .fold(click, u64::min)
    }

    fn render_piece(&mut self, out: &mut [StereoFrame]) {
        let len = out.len();
        out.fill(StereoFrame::SILENCE);
        for slot in &mut self.slots {
            if slot.kind.is_some() {
                slot.render(len, &self.transport);
                slot.mix_into(out);
            }
        }
        let click_on = self.metronome.is_ringing();
        for frame in out.iter_mut() {
            let master = self.master.next_sample();
            let click = if click_on {
                self.metronome.next_sample()
            } else {
                0.0
            };
            *frame = StereoFrame::new(
                limit(frame.l * master + click),
                limit(frame.r * master + click),
            )
            .sanitized();
        }
        self.transport
            .advance(u64::try_from(len).unwrap_or(u64::MAX));
    }

    fn render_block(&mut self, block: &mut [StereoFrame]) {
        let mut done = 0;
        while done < block.len() {
            self.fire_due();
            let remaining = block.len() - done;
            let next = usize::try_from(self.frames_to_next()).unwrap_or(usize::MAX);
            let len = remaining.min(next.max(1));
            if let Some(piece) = block.get_mut(done..done + len) {
                self.render_piece(piece);
            }
            done += len;
        }
    }

    fn publish(&mut self) {
        let shared = &self.shared;
        for slot in &mut self.slots {
            let peak = std::mem::replace(&mut slot.peak, StereoFrame::SILENCE);
            let target = shared.slot(slot.track);
            target.record_peak(peak.l, peak.r);
            target.metrics.record_output_peak(peak.l, peak.r);
            target.metrics.set_active_voices(slot.active_voices());
        }
        shared.publish(
            self.transport.tick(),
            self.transport.is_playing(),
            self.recording,
        );
    }
}

impl Instrument for StudioEngine {
    type Params = StudioParams;

    fn set_params(&mut self, params: &StudioParams) {
        Self::set_params(self, params);
    }

    /// Entrada en vivo: va a la pista seleccionada y, si se graba, a la toma.
    fn handle_event(&mut self, event: NoteEvent) {
        let Some(track) = self.selected else {
            return;
        };
        let tick = self.transport.tick();
        let Some(slot) = self.slots.get_mut(track.get()) else {
            return;
        };
        if slot.kind.is_none() {
            return;
        }
        slot.handle(event);
        slot.live.track(event);
        if self.recording {
            self.record(RecorderMessage::Note { tick, event });
        }
    }

    fn render(&mut self, out: &mut [StereoFrame]) {
        self.follow_song();
        self.follow_transport();
        self.apply_automation();
        for block in out.chunks_mut(STUDIO_BLOCK_FRAMES) {
            self.render_block(block);
        }
        self.publish();
    }

    fn active_voices(&self) -> usize {
        self.slots.iter().map(Slot::active_voices).sum()
    }
}

#[cfg(test)]
mod tests;
