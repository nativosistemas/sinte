//! Instrumento de Sinte Voz (`Singer`): articulación + motor de sonido + efectos.
//!
//! RT-safe (Principio I): todo se reserva en `new`; `render`, `schedule`, `handle_event` y
//! `set_params` no reservan, no toman locks, no registran logs y no tienen caminos de panic.

use super::articulator::{Articulator, SungNote};
use super::backend::VoiceBackend;
use super::bank::{BankSender, DualBackend, VoiceBank};
use super::link::{LyricCommand, LyricLink, LyricSheet};
use super::params::SingerParams;
use super::shared::SingerShared;
use crate::constants::{MASTER_LIMITER_KNEE, PARAM_SMOOTHING_MS, SINGER_CONTROL_FRAMES};
use crate::effects::Effects;
use crate::engine::pan_gains;
use crate::events::{Note, NoteEvent};
use crate::frame::{SampleRate, StereoFrame};
use crate::instrument::Instrument;
use crate::shaper::soft_knee;
use crate::smoother::Smoother;
use std::sync::Arc;

fn limit(x: f32) -> f32 {
    soft_knee(x, MASTER_LIMITER_KNEE, 1.0 - MASTER_LIMITER_KNEE)
}

/// Voz cantada completa.
#[derive(Debug)]
pub struct Singer<B: VoiceBackend = DualBackend> {
    shared: Arc<SingerShared>,
    articulator: Articulator,
    backend: B,
    effects: Effects,
    volume: Smoother,
    pan: Smoother,
    mono: [f32; SINGER_CONTROL_FRAMES],
    position: usize,
    frame: u64,
    reported_drops: u64,
    lyrics: LyricLink,
    sheet: Option<Box<LyricSheet>>,
    cursor: usize,
    live_note: Option<Note>,
}

impl<B: VoiceBackend> Singer<B> {
    /// Crea la voz (reserva todo aquí).
    pub fn new(sample_rate: SampleRate, shared: Arc<SingerShared>, lyrics: LyricLink) -> Self {
        let params = SingerParams::default();
        let smoother = |v: f32| Smoother::new(v, PARAM_SMOOTHING_MS, sample_rate);
        Self {
            shared,
            articulator: Articulator::new(sample_rate),
            backend: B::new(sample_rate),
            effects: Effects::new(&params.effects, sample_rate),
            volume: smoother(params.volume),
            pan: smoother(params.pan),
            mono: [0.0; SINGER_CONTROL_FRAMES],
            position: SINGER_CONTROL_FRAMES,
            frame: 0,
            reported_drops: 0,
            lyrics,
            sheet: None,
            cursor: 0,
            live_note: None,
        }
    }

    /// Aplica una instantánea de parámetros (con suavizado). RT.
    pub fn set_params(&mut self, params: &SingerParams) {
        self.articulator.set_params(params);
        self.effects.set_params(&params.effects);
        self.volume.set_target(params.volume);
        self.pan.set_target(params.pan);
    }

    /// Aplica parámetros sin suavizado (al empezar un render offline).
    pub fn set_params_immediate(&mut self, params: &SingerParams) {
        self.set_params(params);
        self.volume.settle();
        self.pan.settle();
        self.effects.settle();
    }

    /// Agenda una nota cantada para dentro de `due_in` frames (research R8). RT.
    pub fn schedule(&mut self, note: SungNote, due_in: u32) {
        self.articulator
            .schedule_on(note, self.frame + u64::from(due_in));
        self.report_drops();
    }

    /// Agenda el final de una nota para dentro de `due_in` frames. RT.
    pub fn schedule_off(&mut self, note: Note, due_in: u32) {
        self.articulator
            .schedule_off(note, self.frame + u64::from(due_in));
        self.report_drops();
    }

    /// Vacía la agenda y cierra la voz (saltos, loop, stop). RT.
    pub fn clear_schedule(&mut self) {
        self.articulator.clear();
        self.backend.cancel_pending();
        self.live_note = None;
    }

    fn report_drops(&mut self) {
        while self.reported_drops < self.articulator.dropped() {
            self.reported_drops += 1;
            self.shared.metrics.record_dropped_event();
        }
    }

    /// Aplica las órdenes de la letra en vivo. RT.
    fn service_lyrics(&mut self) {
        while let Some(command) = self.lyrics.next_command() {
            match command {
                LyricCommand::Sheet(sheet) => {
                    if let Some(old) = self.sheet.replace(sheet) {
                        self.lyrics.retire(old);
                    }
                    self.cursor = 0;
                }
                LyricCommand::Reset => self.cursor = 0,
            }
            self.publish_cursor();
        }
    }

    fn publish_cursor(&self) {
        self.shared
            .publish_syllable(u32::try_from(self.cursor).unwrap_or(u32::MAX));
    }

    /// Procesa un evento de nota en vivo: canta la sílaba actual de la hoja (o VOWEL) y avanza
    /// al soltar. RT.
    pub fn handle_event(&mut self, event: NoteEvent) {
        self.service_lyrics();
        match event {
            NoteEvent::NoteOn { note, velocity } if velocity > 0 => {
                let syllable = self.sheet.as_ref().and_then(|s| s.get(self.cursor));
                self.articulator.schedule_on(
                    SungNote {
                        note,
                        velocity,
                        syllable,
                    },
                    self.frame,
                );
                self.live_note = Some(note);
                self.report_drops();
            }
            NoteEvent::NoteOn { note, .. } | NoteEvent::NoteOff { note } => {
                self.articulator.schedule_off(note, self.frame);
                if self.live_note == Some(note) {
                    self.live_note = None;
                    self.advance_cursor();
                }
            }
            NoteEvent::AllNotesOff => self.clear_schedule(),
        }
    }

    fn advance_cursor(&mut self) {
        let len = self.sheet.as_ref().map_or(0, |s| s.len());
        if len > 0 {
            self.cursor = (self.cursor + 1) % len;
            self.publish_cursor();
        }
    }

    /// Rellena `out` (RT).
    pub fn render(&mut self, out: &mut [StereoFrame]) {
        self.service_lyrics();
        for frame in out {
            *frame = self.next_frame();
        }
    }

    fn next_frame(&mut self) -> StereoFrame {
        if self.position >= SINGER_CONTROL_FRAMES {
            self.articulator.set_bank_ready(self.backend.has_bank());
            let voice = self.articulator.next_frame();
            if self.articulator.is_sounding() || voice.level > 0.0 {
                self.backend.render(&voice, &mut self.mono);
            } else {
                self.mono = [0.0; SINGER_CONTROL_FRAMES];
            }
            self.position = 0;
            self.report_drops();
        }
        let sample = self.mono.get(self.position).copied().unwrap_or(0.0);
        self.position += 1;
        self.frame += 1;
        let volume = self.volume.next_sample();
        let (gain_l, gain_r) = pan_gains(self.pan.next_sample());
        let (l, r) = self
            .effects
            .process(sample * volume * gain_l, sample * volume * gain_r);
        StereoFrame::new(limit(l), limit(r)).sanitized()
    }

    /// `true` mientras suena la voz, hay notas agendadas o colas de efectos.
    pub fn is_ringing(&self) -> bool {
        self.articulator.is_active() || self.effects.is_running()
    }

    /// 1 si la voz suena, 0 si no.
    pub fn active_voices(&self) -> usize {
        usize::from(self.articulator.is_sounding())
    }

    /// Estado compartido.
    pub fn shared(&self) -> &Arc<SingerShared> {
        &self.shared
    }
}

impl Singer<DualBackend> {
    /// Lado no-RT de la cola de bancos de la voz (spec 023; una sola vez).
    pub fn take_bank_sender(&mut self) -> Option<BankSender> {
        self.backend.take_bank_sender()
    }

    /// Pone un banco antes de sonar (render; fuera del audio).
    pub fn set_bank_immediate(&mut self, bank: Option<Arc<VoiceBank>>) {
        self.backend.set_bank_immediate(bank);
    }
}

impl<B: VoiceBackend> Instrument for Singer<B> {
    type Params = SingerParams;

    fn set_params(&mut self, params: &SingerParams) {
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
