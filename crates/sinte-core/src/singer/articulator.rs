//! Articulación (research R7, R8): decide qué fonema suena en cada momento, la altura (portamento
//! y vibrato) y la intensidad, y entrega un [`VoiceFrame`] cada [`SINGER_CONTROL_FRAMES`] frames.
//!
//! Trabaja sobre una agenda de notas con su tiempo absoluto en frames. Las consonantes de ataque
//! se colocan antes del inicio de la nota para que la vocal caiga en el tiempo; las de coda,
//! antes del final. Todos los tiempos son absolutos: el resultado no depende del tamaño de los
//! bloques de render. RT-safe: arrays de tamaño fijo, sin reservas.

use super::backend::VoiceFrame;
use super::bank::units::{coda_index, onset_index};
use super::bank::{EngineChoice, Prev, UnitCue, UnitKey, Vowel};
use super::params::SingerParams;
use super::phones::{Phone, PhoneClass, PhonePart};
use super::syllable::{SungSyllable, Syllable};
use super::timing::{Plan, Segment, nominal_frames, place, window_start};
use crate::constants::{
    A4_FREQUENCY_HZ, A4_MIDI_NOTE, BANK_ONSET_LEAD_MS, GLIDE_MS, LIVE_ONSET_MAX_MS,
    MAX_ONSET_LEAD_MS, MIN_VOWEL_MS, SINGER_CONTROL_FRAMES, SINGER_LEVEL_RAMP_MS,
    SINGER_SCHEDULE_CAPACITY, SINGER_VELOCITY_RANGE_DB, TRANSITION_CV_MS, TRANSITION_VC_MS,
    TRANSITION_VV_MS, UNIT_TIMELINE_CAPACITY, VEL_TENSION_BOOST, VIBRATO_FADE_MS,
};
use crate::envelope::AdsrEnvelope;
use crate::events::Note;
use crate::frame::SampleRate;
use std::f64::consts::TAU;

/// Nota cantada: altura, velocidad y lo que canta (data-model, «`SungNote`»).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SungNote {
    /// Altura.
    pub note: Note,
    /// Velocidad 1..=127.
    pub velocity: u8,
    /// Sílaba o melisma; `None` canta la vocal de VOWEL.
    pub syllable: Option<SungSyllable>,
}

/// Evento de la agenda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    On(SungNote),
    Off(Note),
}

/// Estado de un evento de la agenda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Todavía no se planificó.
    Pending,
    /// Un Note On cuyo ataque ya está en la línea de tiempo (legato): falta la vocal.
    OnsetPlaced,
    /// Un Note Off cuya coda ya está en la línea de tiempo: falta cerrar la envolvente.
    CodaPlaced,
}

#[derive(Debug, Clone, Copy)]
struct Item {
    at: u64,
    event: Event,
    stage: Stage,
}

/// Nota que suena.
#[derive(Debug, Clone, Copy)]
struct Active {
    note: Note,
    syllable: Option<Syllable>,
    vowel_start: u64,
}

/// Capacidad de la línea de tiempo.
const TIMELINE_CAPACITY: usize = 128;
/// Duración de la transición hacia una oclusión o una explosión, en ms.
const TRANSITION_STOP_MS: f32 = 8.0;

const EMPTY_ITEM: Item = Item {
    at: 0,
    event: Event::Off(Note::LOWEST),
    stage: Stage::Pending,
};

const EMPTY_UNIT: UnitCue = UnitCue {
    key: UnitKey::Ending { vowel: Vowel::A },
    anchor: 0,
    id: 0,
};

const EMPTY_SEGMENT: Segment = Segment {
    at: 0,
    phone: Phone::A,
    part: PhonePart::Steady,
};

/// Articulación de una voz.
#[derive(Debug, Clone)]
pub struct Articulator {
    sample_rate: SampleRate,
    now: u64,
    agenda: [Item; SINGER_SCHEDULE_CAPACITY],
    agenda_len: usize,
    timeline: [Segment; TIMELINE_CAPACITY],
    timeline_len: usize,
    plan: Plan,
    current: Option<Active>,
    last_vowel: Phone,
    free_from: u64,
    envelope: AdsrEnvelope,
    glide: (f64, f64, u64, u64),
    /// Unidades anunciadas al motor de banco (spec 023), en orden de anclaje.
    units: [UnitCue; UNIT_TIMELINE_CAPACITY],
    units_len: usize,
    next_unit: u32,
    vibrato_start: u64,
    velocity: u8,
    dropped: u64,
    params: SingerParams,
    /// `true` si el motor de voz tiene un banco cargado (spec 023).
    bank_ready: bool,
}

impl Articulator {
    /// Articulación en silencio.
    pub fn new(sample_rate: SampleRate) -> Self {
        let params = SingerParams::default();
        let mut articulator = Self {
            sample_rate,
            now: 0,
            agenda: [EMPTY_ITEM; SINGER_SCHEDULE_CAPACITY],
            agenda_len: 0,
            timeline: [EMPTY_SEGMENT; TIMELINE_CAPACITY],
            timeline_len: 0,
            plan: Plan::default(),
            current: None,
            last_vowel: Phone::A,
            free_from: 0,
            envelope: AdsrEnvelope::new(sample_rate),
            glide: (5700.0, 5700.0, 0, 0),
            units: [EMPTY_UNIT; UNIT_TIMELINE_CAPACITY],
            units_len: 0,
            next_unit: 1,
            vibrato_start: 0,
            velocity: 100,
            dropped: 0,
            params,
            bank_ready: false,
        };
        articulator.set_params(&params);
        articulator
    }

    /// Avisa si el motor tiene banco: sin banco, ENGINE=banco canta igual que formantes. RT.
    pub const fn set_bank_ready(&mut self, ready: bool) {
        self.bank_ready = ready;
    }

    /// Aplica los parámetros.
    pub fn set_params(&mut self, params: &SingerParams) {
        self.params = *params;
        self.envelope.set_attack_ms(params.attack_ms);
        self.envelope.set_decay_ms(params.decay_ms);
        self.envelope.set_sustain(params.sustain);
        self.envelope.set_release_ms(params.release_ms);
    }

    /// Frame absoluto del próximo bloque de control.
    pub const fn now(&self) -> u64 {
        self.now
    }

    /// Eventos descartados porque la agenda estaba llena (contador creciente).
    pub const fn dropped(&self) -> u64 {
        self.dropped
    }

    /// `true` mientras suena algo o hay notas en la agenda.
    pub fn is_active(&self) -> bool {
        !self.envelope.is_idle() || self.agenda_len > 0
    }

    /// `true` mientras la envolvente no está en reposo.
    pub fn is_sounding(&self) -> bool {
        !self.envelope.is_idle()
    }

    /// Agenda un Note On en el frame absoluto `at`.
    pub fn schedule_on(&mut self, note: SungNote, at: u64) {
        self.insert(Item {
            at,
            event: Event::On(note),
            stage: Stage::Pending,
        });
    }

    /// Agenda un Note Off en el frame absoluto `at`.
    pub fn schedule_off(&mut self, note: Note, at: u64) {
        self.insert(Item {
            at,
            event: Event::Off(note),
            stage: Stage::Pending,
        });
    }

    /// Vacía la agenda y cierra la envolvente (saltos, loop, stop, All Notes Off).
    pub fn clear(&mut self) {
        self.agenda_len = 0;
        self.envelope.gate_off();
        self.truncate_future();
        let now = self.now;
        let kept = self
            .units
            .get(..self.units_len)
            .map_or(0, |u| u.partition_point(|c| c.anchor <= now));
        self.units_len = kept;
        self.current = None;
        self.free_from = self.now;
    }

    /// Inserta ordenado por tiempo (estable: a igual tiempo, después de los que ya están). Si la
    /// agenda está llena, se descarta el evento más lejano.
    fn insert(&mut self, item: Item) {
        let len = self.agenda_len;
        let index = self
            .agenda
            .get(..len)
            .unwrap_or(&[])
            .partition_point(|i| i.at <= item.at);
        if len == SINGER_SCHEDULE_CAPACITY {
            self.dropped += 1;
            if index >= len {
                return;
            }
        } else {
            self.agenda_len += 1;
        }
        let end = self.agenda_len;
        if let Some(slice) = self.agenda.get_mut(index..end) {
            slice.rotate_right(1);
            if let Some(first) = slice.first_mut() {
                *first = item;
            }
        }
    }

    fn remove_front(&mut self) {
        if let Some(slice) = self.agenda.get_mut(..self.agenda_len) {
            slice.rotate_left(1);
        }
        self.agenda_len = self.agenda_len.saturating_sub(1);
    }

    fn frames(&self, ms: f32) -> u64 {
        u64::from(self.sample_rate.samples_for_ms(ms))
    }

    /// Siguiente bloque de control.
    pub fn next_frame(&mut self) -> VoiceFrame {
        self.process_agenda();
        let mut level = 0.0;
        for _ in 0..SINGER_CONTROL_FRAMES {
            level = self.envelope.next_sample();
        }
        let frame = self.voice_frame(level);
        self.now += SINGER_CONTROL_FRAMES as u64;
        frame
    }

    /// Procesa los eventos del frente de la agenda que ya tocan.
    fn process_agenda(&mut self) {
        let horizon = self.now + SINGER_CONTROL_FRAMES as u64;
        while let Some(item) = self.agenda.first().copied().filter(|_| self.agenda_len > 0) {
            let done = match item.event {
                Event::On(note) => self.process_on(item, note, horizon),
                Event::Off(note) => self.process_off(item, note, horizon),
            };
            if !done {
                break;
            }
        }
    }

    /// Fonemas de ataque de una nota.
    fn onset_of(note: &SungNote) -> &[Phone] {
        match &note.syllable {
            Some(SungSyllable::Syllable(s)) => s.onset(),
            _ => &[],
        }
    }

    /// Devuelve `true` si el evento se consumió.
    fn process_on(&mut self, item: Item, note: SungNote, horizon: u64) -> bool {
        if item.stage == Stage::OnsetPlaced {
            if item.at >= horizon {
                return false;
            }
            self.remove_front();
            self.start_nucleus(note, item.at.max(self.now), true);
            return true;
        }
        let melisma = matches!(note.syllable, Some(SungSyllable::Melisma));
        let legato = self.current.is_some();
        if melisma && legato {
            if item.at >= horizon {
                return false;
            }
            self.remove_front();
            self.melisma(note, item.at.max(self.now));
            return true;
        }
        let onset: Vec0 = Vec0::of(Self::onset_of(&note));
        let mut nominal = nominal_frames(onset.as_slice(), self.sample_rate);
        if self.params.engine == EngineChoice::Bank && self.bank_ready {
            // Los fragmentos del banco empiezan antes de la vocal (su pre-ataque).
            nominal = nominal.max(self.frames(BANK_ONSET_LEAD_MS));
        }
        let earliest = self.current.map_or(self.free_from, |c| {
            c.vowel_start + self.frames(MIN_VOWEL_MS)
        });
        let start = window_start(nominal, item.at, earliest, self.frames(MAX_ONSET_LEAD_MS));
        if start >= horizon {
            return false;
        }
        self.remove_front();
        let (onset_start, vowel_start) = if item.at <= self.now {
            // En vivo: el ataque empieza ahora, comprimido, y la vocal llega después.
            let lead = nominal.min(self.frames(LIVE_ONSET_MAX_MS));
            (self.now, self.now + lead)
        } else {
            (start.max(self.now), item.at)
        };
        self.truncate_future();
        self.plan.clear();
        place(onset.as_slice(), onset_start, vowel_start, &mut self.plan);
        self.commit_plan();
        let prev = if legato {
            Prev::Vowel(vowel_of(self.last_vowel))
        } else {
            Prev::Silence
        };
        let vowel = self.vowel_of_note(&note);
        self.emit_onset(prev, onset.as_slice(), vowel, vowel_start);
        if !legato {
            self.envelope.gate_on();
            self.vibrato_start = vowel_start;
            self.set_pitch(note.note, onset_start, false);
        }
        self.start_nucleus(note, vowel_start, legato);
        true
    }

    /// Devuelve `true` si el evento se consumió.
    fn process_off(&mut self, item: Item, note: Note, horizon: u64) -> bool {
        let Some(active) = self.current.filter(|c| c.note == note) else {
            // Un Note Off de una nota que ya no suena (otra la cortó): se ignora.
            self.remove_front();
            return true;
        };
        if item.stage == Stage::CodaPlaced {
            if item.at >= horizon {
                return false;
            }
            self.remove_front();
            self.envelope.gate_off();
            self.current = None;
            self.free_from = self.free_from.max(item.at);
            return true;
        }
        let next = self.next_legato_on(item.at);
        if let Some((
            _,
            SungNote {
                syllable: Some(SungSyllable::Melisma),
                ..
            },
        )) = next
        {
            if item.at >= horizon {
                return false;
            }
            // La sílaba sigue en el melisma: la coda espera a su final.
            self.remove_front();
            return true;
        }
        let end: Vec0 = Vec0::of(active.syllable.as_ref().map_or(&[][..], tail_of));
        let earliest = active.vowel_start + self.frames(MIN_VOWEL_MS);
        match next {
            Some(next) => self.plan_legato(&end, next, earliest, horizon),
            None => self.plan_coda(item, &end, earliest, horizon),
        }
    }

    /// Note On en legato justo después de `at` (el segundo evento de la agenda).
    fn next_legato_on(&self, at: u64) -> Option<(u64, SungNote)> {
        let tolerance = SINGER_CONTROL_FRAMES as u64;
        self.agenda
            .get(1..self.agenda_len)
            .unwrap_or(&[])
            .iter()
            .take_while(|i| i.at <= at + tolerance)
            .find_map(|i| match i.event {
                Event::On(n) => Some((i.at, n)),
                Event::Off(_) => None,
            })
    }

    /// Coda de esta nota más ataque de la siguiente, terminando en la vocal siguiente.
    fn plan_legato(
        &mut self,
        end: &Vec0,
        next: (u64, SungNote),
        earliest: u64,
        horizon: u64,
    ) -> bool {
        let (next_at, next_note) = next;
        let mut cluster = end.clone();
        cluster.extend(Self::onset_of(&next_note));
        let nominal = nominal_frames(cluster.as_slice(), self.sample_rate);
        let max_lead =
            self.frames(MAX_ONSET_LEAD_MS) + nominal_frames(end.as_slice(), self.sample_rate);
        let start = window_start(nominal, next_at, earliest, max_lead);
        if start >= horizon {
            return false;
        }
        self.remove_front();
        self.truncate_future();
        self.plan.clear();
        place(
            cluster.as_slice(),
            start.max(self.now),
            next_at.max(self.now),
            &mut self.plan,
        );
        self.commit_plan();
        let coda = consonants(end.as_slice());
        let vowel = vowel_of(self.last_vowel);
        let prev = if coda.as_slice().is_empty() {
            Prev::Vowel(vowel)
        } else {
            self.emit(
                UnitKey::Coda {
                    vowel,
                    cluster: coda_index(self.realize(coda.as_slice()).as_slice()),
                },
                start.max(self.now),
            );
            if coda.as_slice().last().is_some_and(|p| p.is_nasal()) {
                Prev::N
            } else {
                Prev::Silence
            }
        };
        let next_vowel = self.vowel_of_note(&next_note);
        self.emit_onset(
            prev,
            Self::onset_of(&next_note),
            next_vowel,
            next_at.max(self.now),
        );
        // El Note On siguiente ya tiene su ataque: solo le falta la vocal.
        if let Some(on) = self
            .agenda
            .get_mut(..self.agenda_len)
            .and_then(|a| a.iter_mut().find(|i| matches!(i.event, Event::On(_))))
        {
            on.stage = Stage::OnsetPlaced;
        }
        true
    }

    /// Coda al final de la nota (sin nota siguiente en legato).
    fn plan_coda(&mut self, item: Item, end: &Vec0, earliest: u64, horizon: u64) -> bool {
        let nominal = nominal_frames(end.as_slice(), self.sample_rate);
        let live = item.at <= self.now;
        let (start, finish) = if live {
            (self.now, self.now + nominal)
        } else {
            (window_start(nominal, item.at, earliest, u64::MAX), item.at)
        };
        if start >= horizon {
            return false;
        }
        self.truncate_future();
        self.plan.clear();
        place(
            end.as_slice(),
            start.max(self.now),
            finish.max(self.now),
            &mut self.plan,
        );
        self.commit_plan();
        let coda = consonants(end.as_slice());
        let vowel = vowel_of(self.last_vowel);
        if coda.as_slice().is_empty() {
            self.emit(UnitKey::Ending { vowel }, finish.max(self.now));
        } else {
            self.emit(
                UnitKey::Coda {
                    vowel,
                    cluster: coda_index(self.realize(coda.as_slice()).as_slice()),
                },
                start.max(self.now),
            );
        }
        if live {
            self.remove_front();
            self.envelope.gate_off();
            self.current = None;
            self.free_from = finish;
        } else if let Some(front) = self.agenda.first_mut() {
            front.stage = Stage::CodaPlaced;
        }
        true
    }

    /// Empieza el núcleo de `note` en `at`: semivocales iniciales y vocal.
    fn start_nucleus(&mut self, note: SungNote, at: u64, legato: bool) {
        let (syllable, vowel) = match note.syllable {
            Some(SungSyllable::Syllable(s)) => (Some(s), s.main_vowel()),
            // Un melisma después de un silencio vuelve a cantar la última vocal.
            Some(SungSyllable::Melisma) => (None, self.last_vowel),
            None => (None, self.params.vowel),
        };
        let mut segments_at = at;
        if let Some(s) = syllable {
            for phone in s.nucleus().iter().take_while(|p| !p.is_vowel()) {
                self.push_segment(Segment {
                    at: segments_at,
                    phone: *phone,
                    part: PhonePart::Steady,
                });
                segments_at += self.frames(GLIDE_MS);
            }
        }
        self.push_segment(Segment {
            at: segments_at,
            phone: vowel,
            part: PhonePart::Steady,
        });
        self.last_vowel = vowel;
        if legato {
            self.set_pitch(note.note, at, true);
        }
        self.velocity = note.velocity;
        self.current = Some(Active {
            note: note.note,
            syllable,
            vowel_start: at,
        });
    }

    /// Melisma en legato: solo cambia la altura.
    fn melisma(&mut self, note: SungNote, at: u64) {
        self.set_pitch(note.note, at, true);
        self.velocity = note.velocity;
        if let Some(active) = self.current.as_mut() {
            active.note = note.note;
        }
    }

    /// Fija la altura en `at`: con portamento si `glide`, de golpe si no.
    fn set_pitch(&mut self, note: Note, at: u64, glide: bool) {
        let target = f64::from(note.value()) * 100.0;
        let from = if glide { self.cents_at(at) } else { target };
        let frames = if glide {
            self.frames(self.params.portamento_ms)
        } else {
            0
        };
        self.glide = (from, target, at, frames);
    }

    fn cents_at(&self, t: u64) -> f64 {
        let (from, to, start, frames) = self.glide;
        if t <= start {
            return if frames == 0 && t == start { to } else { from };
        }
        if frames == 0 || t >= start + frames {
            return to;
        }
        from + (to - from) * ratio(t - start, frames)
    }

    fn vibrato_cents(&self) -> f64 {
        let start = self.vibrato_start + self.frames(self.params.vib_delay_ms);
        if self.now <= start {
            return 0.0;
        }
        let elapsed = self.now - start;
        let fade = ratio(elapsed, self.frames(VIBRATO_FADE_MS).max(1)).min(1.0);
        let seconds = ratio(elapsed, u64::from(self.sample_rate.hz()));
        f64::from(self.params.vibrato_cents)
            * fade
            * (TAU * f64::from(self.params.vib_rate_hz) * seconds).sin()
    }

    /// Ganancia y tensión según la velocidad.
    fn velocity_effects(&self) -> (f32, f32) {
        let v = f32::from(self.velocity) / 127.0;
        let sens = self.params.vel_sens;
        let gain = 10f32.powf((v - 1.0) * sens * SINGER_VELOCITY_RANGE_DB / 20.0);
        let tension =
            (self.params.tension + VEL_TENSION_BOOST * sens * (2.0 * v - 1.0)).clamp(0.0, 1.0);
        (gain, tension)
    }

    fn voice_frame(&self, level: f32) -> VoiceFrame {
        let (current, previous, next) = self.segments_now();
        let next_at = next.map(|s| s.at);
        let dialect = self.params.dialect;
        let elapsed = self.now.saturating_sub(current.at);
        let transition = self.transition_frames(previous, current, next_at);
        let progress = |frames: u64| {
            if frames == 0 {
                1.0
            } else {
                f32_of(ratio(elapsed, frames).min(1.0))
            }
        };
        let blend = progress(transition);
        let level_blend = progress(self.frames(SINGER_LEVEL_RAMP_MS).min(transition));
        let cents = self.cents_at(self.now) + self.vibrato_cents();
        let f0_hz = A4_FREQUENCY_HZ * ((cents / 100.0 - A4_MIDI_NOTE) / 12.0).exp2();
        let (gain, tension) = self.velocity_effects();
        VoiceFrame {
            from: (previous.phone.realized(dialect), previous.part),
            to: (current.phone.realized(dialect), current.part),
            blend,
            level_blend,
            f0_hz,
            level: level * gain,
            breath: self.params.breath,
            tension,
            formant_scale: 1.0 + self.params.formant,
            units: self.upcoming_units(),
            now: self.now,
            release_at: self.release_at(),
            engine: self.params.engine,
        }
    }

    /// Las dos próximas unidades cuyo ancla no pasó hace más de un bloque.
    fn upcoming_units(&self) -> [Option<UnitCue>; 2] {
        let floor = self.now.saturating_sub(SINGER_CONTROL_FRAMES as u64);
        let mut found = self
            .units
            .get(..self.units_len)
            .unwrap_or(&[])
            .iter()
            .filter(|u| u.anchor >= floor);
        [found.next().copied(), found.next().copied()]
    }

    /// Frame del Note Off agendado de la nota que suena.
    fn release_at(&self) -> Option<u64> {
        let note = self.current?.note;
        self.agenda
            .get(..self.agenda_len)?
            .iter()
            .find(|i| matches!(i.event, Event::Off(n) if n == note))
            .map(|i| i.at)
    }

    /// Fonemas realizados por el dialecto.
    fn realize(&self, phones: &[Phone]) -> Vec0 {
        let mut out = Vec0::of(&[]);
        for p in phones {
            out.extend(&[p.realized(self.params.dialect)]);
        }
        out
    }

    /// Vocal que canta una nota.
    fn vowel_of_note(&self, note: &SungNote) -> Vowel {
        vowel_of(match note.syllable {
            Some(SungSyllable::Syllable(s)) => s.main_vowel(),
            Some(SungSyllable::Melisma) => self.last_vowel,
            None => self.params.vowel,
        })
    }

    fn emit_onset(&mut self, prev: Prev, onset: &[Phone], vowel: Vowel, anchor: u64) {
        let cluster = onset_index(self.realize(onset).as_slice());
        self.emit(
            UnitKey::Onset {
                prev,
                cluster,
                vowel,
            },
            anchor,
        );
    }

    /// Anuncia una unidad al motor de banco.
    fn emit(&mut self, key: UnitKey, anchor: u64) {
        if self.units_len == UNIT_TIMELINE_CAPACITY {
            self.units.copy_within(1.., 0);
            self.units_len -= 1;
        }
        if let Some(slot) = self.units.get_mut(self.units_len) {
            *slot = UnitCue {
                key,
                anchor,
                id: self.next_unit,
            };
            self.units_len += 1;
            self.next_unit = self.next_unit.wrapping_add(1).max(1);
        }
    }

    /// Tramo actual, anterior y el siguiente, si hay.
    fn segments_now(&self) -> (Segment, Segment, Option<Segment>) {
        let timeline = self.timeline.get(..self.timeline_len).unwrap_or(&[]);
        let index = timeline.partition_point(|s| s.at <= self.now);
        let fallback = Segment {
            at: 0,
            phone: self.last_vowel,
            part: PhonePart::Steady,
        };
        let current = index
            .checked_sub(1)
            .and_then(|i| timeline.get(i))
            .copied()
            .unwrap_or(fallback);
        let previous = index
            .checked_sub(2)
            .and_then(|i| timeline.get(i))
            .copied()
            .unwrap_or(current);
        (current, previous, timeline.get(index).copied())
    }

    fn transition_frames(&self, from: Segment, to: Segment, next_at: Option<u64>) -> u64 {
        let ms = match (
            from.phone.class().is_vocalic(),
            to.phone.class().is_vocalic(),
        ) {
            _ if matches!(to.part, PhonePart::Closure | PhonePart::Release) => TRANSITION_STOP_MS,
            _ if matches!(to.phone.class(), PhoneClass::Tap | PhoneClass::Trill) => {
                TRANSITION_STOP_MS
            }
            (true, true) => TRANSITION_VV_MS,
            (false, true) => TRANSITION_CV_MS,
            _ => TRANSITION_VC_MS,
        };
        let frames = self.frames(ms);
        match next_at {
            Some(next) => frames.min(next.saturating_sub(to.at) / 2),
            None => frames,
        }
    }

    /// Borra los tramos que empiezan después de ahora.
    fn truncate_future(&mut self) {
        let timeline = self.timeline.get(..self.timeline_len).unwrap_or(&[]);
        self.timeline_len = timeline.partition_point(|s| s.at <= self.now);
    }

    /// Pasa el plan a la línea de tiempo.
    fn commit_plan(&mut self) {
        let plan = self.plan.clone();
        for segment in plan.as_slice() {
            self.push_segment(*segment);
        }
    }

    /// Agrega un tramo; si la línea está llena, descarta los más viejos (conserva dos para la
    /// transición en curso).
    fn push_segment(&mut self, segment: Segment) {
        if self.timeline_len == TIMELINE_CAPACITY {
            let timeline = self.timeline.get(..self.timeline_len).unwrap_or(&[]);
            let keep_from = timeline
                .partition_point(|s| s.at <= self.now)
                .saturating_sub(2)
                .max(1);
            self.timeline.copy_within(keep_from.., 0);
            self.timeline_len -= keep_from;
        }
        if let Some(slot) = self.timeline.get_mut(self.timeline_len) {
            *slot = segment;
            self.timeline_len += 1;
        }
    }
}

/// Vocal de un fonema vocálico (/a/ si no lo es).
fn vowel_of(phone: Phone) -> Vowel {
    Vowel::of(phone).unwrap_or(Vowel::A)
}

/// Solo las consonantes (la coda sin las semivocales finales).
fn consonants(phones: &[Phone]) -> Vec0 {
    let mut out = Vec0::of(&[]);
    for p in phones.iter().filter(|p| !p.class().is_vocalic()) {
        out.extend(&[*p]);
    }
    out
}

/// Semivocales finales y coda de una sílaba.
fn tail_of(syllable: &Syllable) -> &[Phone] {
    let phones = syllable.phones();
    let nucleus = syllable.nucleus();
    let main = nucleus.iter().rposition(|p| p.is_vowel()).unwrap_or(0);
    let start = syllable.onset().len() + main + 1;
    phones.get(start..).unwrap_or(&[])
}

/// `a / b` como `f64` (`b > 0`).
fn ratio(a: u64, b: u64) -> f64 {
    // Frames: valores muy por debajo de 2⁵³, exactos en f64.
    #[allow(clippy::cast_precision_loss)]
    let r = a as f64 / b.max(1) as f64;
    r
}

/// `f64` en `[0, 1]` a `f32`.
fn f32_of(x: f64) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let y = x as f32;
    y
}

/// Lista corta de fonemas en un array fijo (coda + ataque: hasta 16).
#[derive(Debug, Clone)]
struct Vec0 {
    items: [Phone; 16],
    len: usize,
}

impl Vec0 {
    fn of(phones: &[Phone]) -> Self {
        let mut v = Self {
            items: [Phone::A; 16],
            len: 0,
        };
        v.extend(phones);
        v
    }

    fn extend(&mut self, phones: &[Phone]) {
        for phone in phones {
            if let Some(slot) = self.items.get_mut(self.len) {
                *slot = *phone;
                self.len += 1;
            }
        }
    }

    fn as_slice(&self) -> &[Phone] {
        self.items.get(..self.len).unwrap_or(&[])
    }
}
