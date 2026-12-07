//! Estado de edición del estudio, sin ventana (testeable): arreglo, historial, clip
//! seleccionado, toma en curso y envío de la canción compilada al audio.

use sinte_core::constants::STUDIO_MAX_NOTES;
use sinte_core::studio::{
    Arrangement, ArrangementError, AutoPoint, AutoTarget, History, RecorderMessage, SongSender,
    StudioShared, Take, TrackIndex, TrackKind, compile,
};

/// Segundos tras `Started` antes de dar por perdida la toma si el audio ya no graba.
const TAKE_GRACE_SECONDS: f64 = 0.5;

/// Resultado de cerrar una toma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeOutcome {
    /// Se creó un clip con `notes` notas en la pista.
    Recorded {
        /// Pista.
        track: TrackIndex,
        /// Notas del clip.
        notes: usize,
        /// Compases del clip.
        bars: u64,
        /// Se dejaron de añadir notas por el límite.
        truncated: bool,
    },
    /// La toma no tenía notas.
    Empty,
}

/// Toma con el instante (s) en que empezó.
#[derive(Debug, Clone)]
struct ActiveTake {
    take: Take,
    started_at: f64,
    start_tick: u64,
}

/// Estado de edición.
#[derive(Debug, Default)]
pub struct Session {
    arrangement: Arrangement,
    history: History<Arrangement>,
    selected: Option<usize>,
    take: Option<ActiveTake>,
    song_dirty: bool,
    /// Arrastres de perillas que se están grabando (spec 011).
    gestures: Vec<(TrackIndex, AutoTarget, Vec<AutoPoint>)>,
}

impl Session {
    /// Sesión con un arreglo (la canción se envía en el siguiente [`Session::sync_song`]).
    pub fn new(arrangement: Arrangement) -> Self {
        Self {
            arrangement,
            song_dirty: true,
            ..Self::default()
        }
    }

    /// Arreglo actual.
    pub const fn arrangement(&self) -> &Arrangement {
        &self.arrangement
    }

    /// Clip seleccionado.
    pub const fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Selecciona un clip (o ninguno).
    pub fn select(&mut self, clip: Option<usize>) {
        self.selected = clip.filter(|i| *i < self.arrangement.clips().len());
    }

    /// `true` si hay algo que deshacer / rehacer.
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    /// `true` si hay algo que rehacer.
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Sustituye el arreglo (abrir o crear un proyecto): olvida historial, selección y toma.
    pub fn replace(&mut self, arrangement: Arrangement) {
        *self = Self::new(arrangement);
    }

    /// Aplica un cambio deshacible.
    ///
    /// # Errors
    /// El error del cambio; en ese caso nada cambia.
    pub fn edit<T>(
        &mut self,
        change: impl FnOnce(&mut Arrangement) -> Result<T, ArrangementError>,
    ) -> Result<T, ArrangementError> {
        let before = self.arrangement.clone();
        let result = change(&mut self.arrangement);
        match &result {
            Ok(_) => {
                self.history.record(before);
                self.song_dirty = true;
            }
            Err(_) => self.arrangement = before,
        }
        result
    }

    /// Deshace el último cambio.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.history.undo(&self.arrangement) else {
            return false;
        };
        self.arrangement = previous;
        self.after_history();
        true
    }

    /// Rehace el último cambio deshecho.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.history.redo(&self.arrangement) else {
            return false;
        };
        self.arrangement = next;
        self.after_history();
        true
    }

    fn after_history(&mut self) {
        self.song_dirty = true;
        self.select(self.selected);
    }

    /// Duplica el clip seleccionado y selecciona la copia.
    ///
    /// # Errors
    /// Sin selección, o la copia no cabe.
    pub fn duplicate_selected(&mut self) -> Result<usize, ArrangementError> {
        let clip = self.selected.ok_or(ArrangementError::NoSuchClip)?;
        let copy = self.edit(|a| a.duplicate(clip))?;
        self.selected = Some(copy);
        Ok(copy)
    }

    /// Borra el clip seleccionado.
    ///
    /// # Errors
    /// Sin selección.
    pub fn delete_selected(&mut self) -> Result<(), ArrangementError> {
        let clip = self.selected.ok_or(ArrangementError::NoSuchClip)?;
        self.edit(|a| a.remove(clip))?;
        self.selected = None;
        Ok(())
    }

    /// Mueve un clip durante un arrastre (sin historial ni envío: ver [`Session::finish_move`]).
    pub fn drag_to(&mut self, clip: usize, start: u64) {
        let _ = self.arrangement.move_to(clip, start);
    }

    /// Termina un arrastre que empezó con el arreglo `before`: guarda el paso en el historial si
    /// el clip se movió y envía la canción.
    pub fn finish_move(&mut self, before: Arrangement) {
        if before != self.arrangement {
            self.history.record(before);
            self.song_dirty = true;
        }
    }

    /// Borra los clips de una pista. No se puede deshacer (FR-1003): el historial se vacía para
    /// que ningún paso devuelva clips a una pista que ya no existe.
    pub fn remove_track(&mut self, track: TrackIndex) {
        if self.arrangement.remove_track(track) > 0 {
            self.song_dirty = true;
        }
        self.history.clear();
        self.selected = None;
    }

    /// Envía la canción si cambió (si la cola está llena, se reintenta en el siguiente frame) y
    /// suelta las canciones que devolvió el audio.
    pub fn sync_song(&mut self, songs: &mut SongSender) {
        songs.collect();
        if self.song_dirty {
            if songs.send(compile(&self.arrangement)).is_ok() {
                self.song_dirty = false;
            } else {
                tracing::debug!(event = "studio_song_dropped");
            }
        }
    }

    /// Graba los arrastres de perillas mientras el estudio graba (spec 011): cada frame añade el
    /// valor de los controles que se están arrastrando en la posición actual; al soltar (o al dejar
    /// de grabar) el gesto sustituye la automatización de su tramo, como un paso deshacible.
    ///
    /// # Errors
    /// El límite de puntos; el gesto se descarta.
    pub fn sample_automation(&mut self, shared: &StudioShared) -> Result<(), ArrangementError> {
        let recording = shared.is_recording();
        let tick = shared.position();
        let mut active = Vec::new();
        if recording {
            for (track, kind) in shared.tracks() {
                for target in AutoTarget::for_kind(kind) {
                    if target.is_editing(shared, track) {
                        active.push((track, target));
                        self.record_point(track, target, tick, target.get(shared, track));
                    }
                }
            }
        }
        let (still, done): (Vec<_>, Vec<_>) = std::mem::take(&mut self.gestures)
            .into_iter()
            .partition(|(t, g, _)| active.contains(&(*t, *g)));
        self.gestures = still;
        let mut result = Ok(());
        for (track, target, points) in done {
            if let Err(error) = self.edit(|a| a.write_automation(track, target, &points)) {
                result = Err(error);
            }
        }
        result
    }

    fn record_point(&mut self, track: TrackIndex, target: AutoTarget, tick: u64, value: f32) {
        let point = AutoPoint { tick, value };
        match self
            .gestures
            .iter_mut()
            .find(|(t, g, _)| *t == track && *g == target)
        {
            Some((_, _, points)) => match points.last_mut() {
                Some(last) if last.tick >= tick => last.value = value,
                _ => points.push(point),
            },
            None => self.gestures.push((track, target, vec![point])),
        }
    }

    /// `true` si se está grabando algún arrastre.
    pub fn is_recording_gesture(&self) -> bool {
        !self.gestures.is_empty()
    }

    /// Borra la automatización de una pista (deshacible). Devuelve `false` si no tenía.
    pub fn clear_automation(&mut self, track: TrackIndex) -> bool {
        if !self.arrangement.lanes().iter().any(|l| l.track == track) {
            return false;
        }
        self.edit(|a| Ok(a.clear_automation(track))).is_ok()
    }

    /// Inicio y pista de la toma en curso, si hay.
    pub fn take(&self) -> Option<(TrackIndex, u64)> {
        self.take.as_ref().map(|t| (t.take.track(), t.start_tick))
    }

    /// Atiende un mensaje del audio. Devuelve el resultado si cerró una toma.
    pub fn on_recorder(&mut self, message: RecorderMessage, now: f64) -> Option<TakeOutcome> {
        match message {
            RecorderMessage::Started { track, tick } => {
                let closed = self.close_take(tick);
                self.take = Some(ActiveTake {
                    take: Take::new(track, tick),
                    started_at: now,
                    start_tick: tick,
                });
                closed
            }
            RecorderMessage::Note { tick, event } => {
                let room = STUDIO_MAX_NOTES.saturating_sub(self.arrangement.note_count());
                if let Some(active) = &mut self.take {
                    active.take.push(tick, event, room);
                }
                None
            }
            RecorderMessage::Stopped { tick } => self.close_take(tick),
        }
    }

    /// Cierra la toma si el audio dejó de grabar sin que llegara `Stopped` (cola llena).
    pub fn check_lost_take(&mut self, shared: &StudioShared, now: f64) -> Option<TakeOutcome> {
        let lost = self
            .take
            .as_ref()
            .is_some_and(|t| now - t.started_at > TAKE_GRACE_SECONDS && !shared.is_recording());
        if lost {
            self.close_take(shared.position())
        } else {
            None
        }
    }

    fn close_take(&mut self, tick: u64) -> Option<TakeOutcome> {
        let active = self.take.take()?;
        let (track, truncated) = (active.take.track(), active.take.is_truncated());
        let Some(clip) = active.take.finish(tick) else {
            return Some(TakeOutcome::Empty);
        };
        let notes = clip.notes().len();
        let bars = clip.length() / sinte_core::constants::TICKS_PER_BAR;
        match self.edit(|a| a.add(clip)) {
            Ok(index) => {
                self.selected = Some(index);
                Some(TakeOutcome::Recorded {
                    track,
                    notes,
                    bars,
                    truncated,
                })
            }
            Err(_) => Some(TakeOutcome::Empty),
        }
    }
}

/// Añade una pista del tipo dado en la primera ranura libre y la selecciona. Las DRUMS empiezan
/// con SEQ en ON (FR-1031): al cargar un kit, su patrón suena con el transporte.
pub fn add_track(shared: &StudioShared, kind: TrackKind) -> Option<TrackIndex> {
    let slot = shared.first_free()?;
    if kind == TrackKind::Drums {
        // 1 siempre es válido para un interruptor.
        let _ = shared
            .slot(slot)
            .drums
            .params
            .set(sinte_core::drums::DrumParamId::Seq, 1.0);
    }
    shared.slot(slot).set_kind(Some(kind));
    shared.select(Some(slot));
    tracing::info!(
        event = "studio_track_added",
        slot = slot.number(),
        kind = kind.key()
    );
    Some(slot)
}

/// Vacía la ranura de una pista, restablece su mezcla y selecciona otra si queda.
pub fn remove_track(shared: &StudioShared, session: &mut Session, track: TrackIndex) {
    let kind = shared.slot(track).kind();
    shared.slot(track).set_kind(None);
    for id in [
        sinte_core::studio::StudioParamId::volume(track),
        sinte_core::studio::StudioParamId::pan(track),
        sinte_core::studio::StudioParamId::mute(track),
        sinte_core::studio::StudioParamId::solo(track),
    ] {
        shared.params.reset(id);
    }
    session.remove_track(track);
    if shared.selected() == Some(track) {
        shared.select(shared.tracks().map(|(t, _)| t).next());
    }
    tracing::info!(
        event = "studio_track_removed",
        slot = track.number(),
        kind = kind.map_or("", TrackKind::key)
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::constants::TICKS_PER_BAR;
    use sinte_core::studio::{Clip, song_channel};
    use sinte_core::{EngineMetrics, Note, NoteEvent};
    use std::sync::Arc;

    fn t(i: usize) -> TrackIndex {
        TrackIndex::new(i).unwrap()
    }

    fn clip(start: u64) -> Clip {
        Clip::new(t(0), start, TICKS_PER_BAR, vec![]).unwrap()
    }

    #[test]
    fn edits_are_undoable_and_failed_edits_change_nothing() {
        let mut s = Session::default();
        s.edit(|a| a.add(clip(0))).unwrap();
        s.select(Some(0));
        s.duplicate_selected().unwrap();
        assert_eq!(s.arrangement().clips().len(), 2);
        assert_eq!(s.selected(), Some(1));
        assert!(s.edit(|a| a.move_to(9, 0)).is_err());
        assert_eq!(s.arrangement().clips().len(), 2);
        assert!(s.undo());
        assert_eq!(s.arrangement().clips().len(), 1);
        assert_eq!(s.selected(), None, "la selección apuntaba a la copia");
        assert!(s.redo());
        assert_eq!(s.arrangement().clips().len(), 2);
        s.select(Some(0));
        s.delete_selected().unwrap();
        assert_eq!(s.arrangement().clips().len(), 1);
    }

    #[test]
    fn drags_make_one_history_step() {
        let mut s = Session::new(Arrangement::new());
        s.edit(|a| a.add(clip(0))).unwrap();
        let before = s.arrangement().clone();
        s.drag_to(0, 960);
        s.drag_to(0, 1_920);
        s.finish_move(before);
        assert_eq!(s.arrangement().get(0).map(Clip::start), Some(1_920));
        assert!(s.undo());
        assert_eq!(s.arrangement().get(0).map(Clip::start), Some(0));
    }

    #[test]
    fn takes_become_clips_and_can_be_undone() {
        let mut s = Session::default();
        let n = Note::new(60).unwrap();
        assert_eq!(
            s.on_recorder(
                RecorderMessage::Started {
                    track: t(2),
                    tick: 100
                },
                0.0
            ),
            None
        );
        assert_eq!(s.take(), Some((t(2), 100)));
        s.on_recorder(
            RecorderMessage::Note {
                tick: 200,
                event: NoteEvent::note_on(n, 90),
            },
            0.1,
        );
        let outcome = s.on_recorder(RecorderMessage::Stopped { tick: 5_000 }, 0.2);
        assert_eq!(
            outcome,
            Some(TakeOutcome::Recorded {
                track: t(2),
                notes: 1,
                bars: 2,
                truncated: false
            })
        );
        assert_eq!(s.take(), None);
        assert!(s.undo());
        assert!(s.arrangement().is_empty());
        s.on_recorder(
            RecorderMessage::Started {
                track: t(2),
                tick: 0,
            },
            1.0,
        );
        assert_eq!(
            s.on_recorder(RecorderMessage::Stopped { tick: 10 }, 1.1),
            Some(TakeOutcome::Empty)
        );
    }

    #[test]
    fn a_lost_stop_still_closes_the_take() {
        let shared = StudioShared::new(Arc::new(EngineMetrics::new()));
        let mut s = Session::default();
        s.on_recorder(
            RecorderMessage::Started {
                track: t(0),
                tick: 0,
            },
            0.0,
        );
        assert_eq!(s.check_lost_take(&shared, 0.1), None, "margen tras empezar");
        assert_eq!(s.check_lost_take(&shared, 1.0), Some(TakeOutcome::Empty));
    }

    #[test]
    fn songs_are_sent_once_per_change() {
        let (mut tx, mut rx) = song_channel();
        let mut s = Session::new(Arrangement::new());
        s.sync_song(&mut tx);
        let mut current = Box::default();
        assert!(rx.swap_into(&mut current));
        s.sync_song(&mut tx);
        assert!(!rx.swap_into(&mut current), "sin cambios no se reenvía");
        s.edit(|a| a.add(clip(0))).unwrap();
        s.sync_song(&mut tx);
        assert!(rx.swap_into(&mut current));
        assert_eq!(current.len(), 0, "clip sin notas");
    }

    #[test]
    fn knob_drags_are_recorded_as_one_undoable_step() {
        use sinte_core::ParamId;
        let shared = StudioShared::new(Arc::new(EngineMetrics::new()));
        add_track(&shared, TrackKind::Sinte);
        let mut s = Session::default();
        let store = &shared.slot(t(0)).synth;
        store.begin_edit(ParamId::Cutoff);
        store.set(ParamId::Cutoff, 500.0).unwrap();
        s.sample_automation(&shared).unwrap();
        assert!(!s.is_recording_gesture(), "sin REC no se graba");
        shared.publish(960, true, true);
        s.sample_automation(&shared).unwrap();
        shared.publish(1_920, true, true);
        store.set(ParamId::Cutoff, 900.0).unwrap();
        s.sample_automation(&shared).unwrap();
        assert!(s.is_recording_gesture());
        assert!(s.arrangement().lanes().is_empty(), "se escribe al soltar");
        store.end_edit(ParamId::Cutoff);
        s.sample_automation(&shared).unwrap();
        let lane = &s.arrangement().lanes()[0];
        assert_eq!(lane.target, AutoTarget::Synth(ParamId::Cutoff));
        let ticks: Vec<u64> = lane.points.iter().map(|p| p.tick).collect();
        assert_eq!(ticks, vec![960, 1_920]);
        assert!(s.undo());
        assert_eq!(s.arrangement().lanes().len(), 0);
        assert!(s.redo());
        assert!(s.clear_automation(t(0)));
        assert!(!s.clear_automation(t(0)));
    }

    #[test]
    fn tracks_are_added_and_removed() {
        let shared = StudioShared::new(Arc::new(EngineMetrics::new()));
        let mut s = Session::default();
        assert_eq!(add_track(&shared, TrackKind::Drums), Some(t(0)));
        let seq = shared
            .slot(t(0))
            .drums
            .params
            .get(sinte_core::drums::DrumParamId::Seq);
        assert!(seq >= 0.5, "las DRUMS nuevas empiezan con SEQ en ON");
        assert_eq!(add_track(&shared, TrackKind::Sinte), Some(t(1)));
        assert_eq!(shared.selected(), Some(t(1)));
        s.edit(|a| a.add(Clip::new(t(1), 0, TICKS_PER_BAR, vec![]).unwrap()))
            .unwrap();
        remove_track(&shared, &mut s, t(1));
        assert!(s.arrangement().is_empty());
        assert!(!s.can_undo());
        assert_eq!(shared.selected(), Some(t(0)));
        for _ in 0..7 {
            add_track(&shared, TrackKind::Sinte);
        }
        assert_eq!(add_track(&shared, TrackKind::Sinte), None, "máximo 8");
    }
}
