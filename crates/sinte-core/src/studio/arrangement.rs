//! Arreglo de la canción (data-model «Arreglo»): clips con notas en posiciones musicales.
//! Vive fuera del hilo de audio (GUI, archivo, render); el audio recibe su compilación
//! ([`super::song::Song`]). Toda operación respeta los límites de FR-1070.

use super::automation::{AutoPoint, AutoTarget, Lane, replace_span};
use super::time::beat_round;
use crate::constants::{
    STUDIO_MAX_AUTOMATION_POINTS, STUDIO_MAX_CLIPS, STUDIO_MAX_NOTES, STUDIO_MAX_TICKS,
    STUDIO_MAX_TRACKS, TICKS_PER_BAR,
};
use crate::events::Note;
use crate::singer::Lyric;
use thiserror::Error;

/// Índice de pista (ranura) validado: `0..8`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TrackIndex(u8);

impl TrackIndex {
    /// Pista `index` si `index < 8`.
    pub fn new(index: usize) -> Option<Self> {
        (index < STUDIO_MAX_TRACKS)
            .then(|| u8::try_from(index).ok())
            .flatten()
            .map(Self)
    }

    /// Índice (0-based).
    pub const fn get(self) -> usize {
        self.0 as usize
    }

    /// Número visible (1-based).
    pub const fn number(self) -> usize {
        self.get() + 1
    }

    /// Las 8 pistas en orden.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..STUDIO_MAX_TRACKS).filter_map(Self::new)
    }
}

/// Violación de un límite o referencia inválida.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum ArrangementError {
    /// Más clips de los permitidos.
    #[error("demasiados clips (máximo {STUDIO_MAX_CLIPS})")]
    TooManyClips,
    /// Más notas de las permitidas.
    #[error("demasiadas notas (máximo {STUDIO_MAX_NOTES})")]
    TooManyNotes,
    /// Posición o duración fuera de la canción o no alineada al compás.
    #[error("clip fuera de los límites de la canción")]
    OutOfRange,
    /// Nota con duración nula, velocidad inválida o fuera de su clip.
    #[error("nota inválida")]
    InvalidNote,
    /// Más puntos de automatización de los permitidos (spec 011).
    #[error("demasiados puntos de automatización (máximo {STUDIO_MAX_AUTOMATION_POINTS})")]
    TooManyPoints,
    /// El clip no existe.
    #[error("el clip no existe")]
    NoSuchClip,
}

/// Nota grabada, relativa al inicio de su clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipNote {
    /// Inicio desde el principio del clip (ticks).
    pub offset: u64,
    /// Duración (ticks, ≥ 1).
    pub length: u64,
    /// Nota MIDI.
    pub note: Note,
    /// Velocidad (1–127).
    pub velocity: u8,
}

impl ClipNote {
    /// Fin de la nota relativo al clip.
    pub const fn end(&self) -> u64 {
        self.offset.saturating_add(self.length)
    }
}

/// Clip: tramo de una pista con sus notas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clip {
    track: TrackIndex,
    start: u64,
    length: u64,
    notes: Vec<ClipNote>,
    /// Letra de un clip de una pista VOZ (spec 022).
    lyric: Option<Lyric>,
}

impl Clip {
    /// Clip validado: `length` múltiplo del compás (≥ 1), dentro de la canción, y cada nota con
    /// duración ≥ 1, velocidad 1–127 y dentro del clip. Las notas se ordenan por inicio.
    ///
    /// # Errors
    /// [`ArrangementError::OutOfRange`], [`ArrangementError::InvalidNote`] o
    /// [`ArrangementError::TooManyNotes`].
    pub fn new(
        track: TrackIndex,
        start: u64,
        length: u64,
        mut notes: Vec<ClipNote>,
    ) -> Result<Self, ArrangementError> {
        let aligned = length >= TICKS_PER_BAR && length.is_multiple_of(TICKS_PER_BAR);
        if !aligned || start.saturating_add(length) > STUDIO_MAX_TICKS {
            return Err(ArrangementError::OutOfRange);
        }
        if notes.len() > STUDIO_MAX_NOTES {
            return Err(ArrangementError::TooManyNotes);
        }
        let valid =
            |n: &ClipNote| n.length >= 1 && (1..=127).contains(&n.velocity) && n.end() <= length;
        if !notes.iter().all(valid) {
            return Err(ArrangementError::InvalidNote);
        }
        notes.sort_by_key(|n| (n.offset, n.note.value()));
        Ok(Self {
            track,
            start,
            length,
            notes,
            lyric: None,
        })
    }

    /// El mismo clip con otra letra (spec 022).
    #[must_use]
    pub fn with_lyric(self, lyric: Option<Lyric>) -> Self {
        Self { lyric, ..self }
    }

    /// Letra del clip.
    pub const fn lyric(&self) -> Option<&Lyric> {
        self.lyric.as_ref()
    }

    /// Pista.
    pub const fn track(&self) -> TrackIndex {
        self.track
    }

    /// Inicio (ticks).
    pub const fn start(&self) -> u64 {
        self.start
    }

    /// Duración (ticks, múltiplo del compás).
    pub const fn length(&self) -> u64 {
        self.length
    }

    /// Fin (ticks).
    pub const fn end(&self) -> u64 {
        self.start + self.length
    }

    /// Notas, ordenadas por inicio.
    pub fn notes(&self) -> &[ClipNote] {
        &self.notes
    }

    /// Mismo clip en otra posición (sin validar: lo hace quien llama).
    fn at(&self, start: u64) -> Self {
        Self {
            start,
            ..self.clone()
        }
    }
}

/// Todos los clips de la canción.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Arrangement {
    clips: Vec<Clip>,
    /// Automatización por pista y parámetro (spec 011).
    lanes: Vec<Lane>,
}

impl Arrangement {
    /// Arreglo vacío.
    pub const fn new() -> Self {
        Self {
            clips: Vec::new(),
            lanes: Vec::new(),
        }
    }

    /// Carriles de automatización.
    pub fn lanes(&self) -> &[Lane] {
        &self.lanes
    }

    /// Puntos de automatización en total.
    pub fn point_count(&self) -> usize {
        self.lanes.iter().map(|l| l.points.len()).sum()
    }

    /// Graba puntos en el carril `(track, target)`: sustituyen el tramo que cubren. Los puntos se
    /// sanean y ordenan; si dos caen en el mismo tick, gana el último.
    ///
    /// # Errors
    /// [`ArrangementError::TooManyPoints`] o [`ArrangementError::OutOfRange`] (tick fuera de la
    /// canción); en ese caso nada cambia.
    pub fn write_automation(
        &mut self,
        track: TrackIndex,
        target: AutoTarget,
        recorded: &[AutoPoint],
    ) -> Result<(), ArrangementError> {
        if recorded.iter().any(|p| p.tick > STUDIO_MAX_TICKS) {
            return Err(ArrangementError::OutOfRange);
        }
        let mut points: Vec<AutoPoint> = recorded
            .iter()
            .map(|p| AutoPoint {
                tick: p.tick,
                value: target.sanitize(p.value),
            })
            .collect();
        points.sort_by_key(|p| p.tick);
        points.reverse();
        points.dedup_by_key(|p| p.tick);
        points.reverse();
        let existing = self
            .lanes
            .iter()
            .position(|l| l.track == track && l.target == target);
        let index = existing.unwrap_or_else(|| {
            self.lanes.push(Lane {
                track,
                target,
                points: Vec::new(),
            });
            self.lanes.len() - 1
        });
        let before = self.point_count();
        let lane = self
            .lanes
            .get_mut(index)
            .ok_or(ArrangementError::NoSuchClip)?;
        let old = lane.points.clone();
        replace_span(&mut lane.points, &points);
        if before - old.len() + lane.points.len() > STUDIO_MAX_AUTOMATION_POINTS {
            lane.points = old;
            self.lanes.retain(|l| !l.points.is_empty());
            return Err(ArrangementError::TooManyPoints);
        }
        Ok(())
    }

    /// Añade un carril ya validado (al leer un proyecto).
    ///
    /// # Errors
    /// Los de [`Arrangement::write_automation`].
    pub fn add_lane(&mut self, lane: &Lane) -> Result<(), ArrangementError> {
        self.write_automation(lane.track, lane.target, &lane.points)
    }

    /// Borra la automatización de una pista; devuelve cuántos carriles.
    pub fn clear_automation(&mut self, track: TrackIndex) -> usize {
        let before = self.lanes.len();
        self.lanes.retain(|l| l.track != track);
        before - self.lanes.len()
    }

    /// `true` si no hay clips ni automatización.
    pub fn is_blank(&self) -> bool {
        self.clips.is_empty() && self.lanes.is_empty()
    }

    /// Clips en orden de creación.
    pub fn clips(&self) -> &[Clip] {
        &self.clips
    }

    /// Clip `index`.
    pub fn get(&self, index: usize) -> Option<&Clip> {
        self.clips.get(index)
    }

    /// `true` si no hay clips.
    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    /// Notas en total.
    pub fn note_count(&self) -> usize {
        self.clips.iter().map(|c| c.notes.len()).sum()
    }

    /// Fin del último clip (0 si no hay clips).
    pub fn end_tick(&self) -> u64 {
        self.clips.iter().map(Clip::end).max().unwrap_or(0)
    }

    /// Añade un clip y devuelve su índice.
    ///
    /// # Errors
    /// [`ArrangementError::TooManyClips`] o [`ArrangementError::TooManyNotes`].
    pub fn add(&mut self, clip: Clip) -> Result<usize, ArrangementError> {
        if self.clips.len() >= STUDIO_MAX_CLIPS {
            return Err(ArrangementError::TooManyClips);
        }
        if self.note_count() + clip.notes.len() > STUDIO_MAX_NOTES {
            return Err(ArrangementError::TooManyNotes);
        }
        self.clips.push(clip);
        Ok(self.clips.len() - 1)
    }

    /// Mueve un clip a `start`, ajustado a la negra y dentro de la canción. Devuelve el inicio
    /// aplicado.
    ///
    /// # Errors
    /// [`ArrangementError::NoSuchClip`].
    pub fn move_to(&mut self, index: usize, start: u64) -> Result<u64, ArrangementError> {
        let clip = self
            .clips
            .get_mut(index)
            .ok_or(ArrangementError::NoSuchClip)?;
        let latest = STUDIO_MAX_TICKS - clip.length;
        // `latest` es múltiplo del compás (y por tanto de la negra).
        let start = beat_round(start).min(latest);
        clip.start = start;
        Ok(start)
    }

    /// Cambia la letra de un clip (spec 022).
    ///
    /// # Errors
    /// [`ArrangementError::NoSuchClip`].
    pub fn set_lyric(
        &mut self,
        index: usize,
        lyric: Option<Lyric>,
    ) -> Result<(), ArrangementError> {
        let clip = self
            .clips
            .get_mut(index)
            .ok_or(ArrangementError::NoSuchClip)?;
        clip.lyric = lyric;
        Ok(())
    }

    /// Duplica un clip justo detrás de él (con su letra) y devuelve el índice de la copia.
    ///
    /// # Errors
    /// [`ArrangementError::NoSuchClip`], [`ArrangementError::OutOfRange`] si la copia no cabe, o
    /// los límites de [`Arrangement::add`].
    pub fn duplicate(&mut self, index: usize) -> Result<usize, ArrangementError> {
        let clip = self.get(index).ok_or(ArrangementError::NoSuchClip)?;
        if clip.end() + clip.length > STUDIO_MAX_TICKS {
            return Err(ArrangementError::OutOfRange);
        }
        let copy = clip.at(clip.end());
        self.add(copy)
    }

    /// Borra un clip y lo devuelve.
    ///
    /// # Errors
    /// [`ArrangementError::NoSuchClip`].
    pub fn remove(&mut self, index: usize) -> Result<Clip, ArrangementError> {
        if index >= self.clips.len() {
            return Err(ArrangementError::NoSuchClip);
        }
        Ok(self.clips.remove(index))
    }

    /// Borra todos los clips de una pista; devuelve cuántos.
    pub fn remove_track(&mut self, track: TrackIndex) -> usize {
        let before = self.clips.len();
        self.clips.retain(|c| c.track != track);
        self.lanes.retain(|l| l.track != track);
        before - self.clips.len()
    }

    /// Cambia la pista de todos los clips según `map` (al compactar pistas al abrir un
    /// proyecto); los clips de pistas sin destino se borran.
    pub fn remap_tracks(&mut self, map: impl Fn(TrackIndex) -> Option<TrackIndex>) {
        self.clips.retain_mut(|clip| match map(clip.track) {
            Some(track) => {
                clip.track = track;
                true
            }
            None => false,
        });
        self.lanes.retain_mut(|lane| match map(lane.track) {
            Some(track) => {
                lane.track = track;
                true
            }
            None => false,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::TICKS_PER_BEAT;

    const BAR: u64 = TICKS_PER_BAR;

    fn t(i: usize) -> TrackIndex {
        TrackIndex::new(i).unwrap_or_else(|| unreachable!())
    }

    fn note(offset: u64, length: u64, value: u8) -> ClipNote {
        ClipNote {
            offset,
            length,
            note: Note::new(value).unwrap_or(Note::LOWEST),
            velocity: 100,
        }
    }

    fn clip(start: u64, notes: Vec<ClipNote>) -> Clip {
        Clip::new(t(0), start, BAR, notes).unwrap_or_else(|e| unreachable!("{e}"))
    }

    #[test]
    fn track_index_validation() {
        assert!(TrackIndex::new(7).is_some());
        assert!(TrackIndex::new(8).is_none());
        assert_eq!(TrackIndex::all().count(), 8);
        assert_eq!(t(2).number(), 3);
    }

    #[test]
    fn clip_validation() {
        assert_eq!(
            Clip::new(t(0), 0, BAR - 1, vec![]),
            Err(ArrangementError::OutOfRange)
        );
        assert_eq!(
            Clip::new(t(0), STUDIO_MAX_TICKS - BAR + 1, BAR, vec![]),
            Err(ArrangementError::OutOfRange)
        );
        assert_eq!(
            Clip::new(t(0), 0, BAR, vec![note(BAR - 10, 11, 60)]),
            Err(ArrangementError::InvalidNote)
        );
        assert_eq!(
            Clip::new(t(0), 0, BAR, vec![note(0, 0, 60)]),
            Err(ArrangementError::InvalidNote)
        );
        let mut silent = note(0, 1, 60);
        silent.velocity = 0;
        assert_eq!(
            Clip::new(t(0), 0, BAR, vec![silent]),
            Err(ArrangementError::InvalidNote)
        );
        let c = clip(BAR, vec![note(960, 10, 64), note(0, 10, 60)]);
        assert_eq!(c.notes().first().map(|n| n.offset), Some(0), "ordenadas");
        assert_eq!(c.end(), 2 * BAR);
    }

    #[test]
    fn move_snaps_to_beats_and_stays_inside() {
        let mut a = Arrangement::new();
        let i = a.add(clip(0, vec![])).unwrap_or_default();
        assert_eq!(a.move_to(i, 1_500), Ok(2 * TICKS_PER_BEAT));
        assert_eq!(a.move_to(i, u64::MAX / 2), Ok(STUDIO_MAX_TICKS - BAR));
        assert_eq!(a.move_to(9, 0), Err(ArrangementError::NoSuchClip));
    }

    #[test]
    fn duplicate_places_a_copy_right_after() {
        let mut a = Arrangement::new();
        let i = a.add(clip(BAR, vec![note(0, 10, 60)])).unwrap_or_default();
        let j = a.duplicate(i).unwrap_or_default();
        assert_eq!(a.get(j).map(Clip::start), Some(2 * BAR));
        assert_eq!(a.note_count(), 2);
        assert_eq!(a.end_tick(), 3 * BAR);
        let last = a
            .add(clip(STUDIO_MAX_TICKS - BAR, vec![]))
            .unwrap_or_default();
        assert_eq!(a.duplicate(last), Err(ArrangementError::OutOfRange));
    }

    #[test]
    fn limits_are_enforced() {
        let mut a = Arrangement::new();
        for _ in 0..STUDIO_MAX_CLIPS {
            assert!(a.add(clip(0, vec![])).is_ok());
        }
        assert_eq!(a.add(clip(0, vec![])), Err(ArrangementError::TooManyClips));
        let mut b = Arrangement::new();
        let many: Vec<_> = (0..STUDIO_MAX_NOTES as u64)
            .map(|i| note(i % BAR, 1, 60))
            .collect();
        assert!(b.add(clip(0, many)).is_ok());
        assert_eq!(
            b.add(clip(0, vec![note(0, 1, 60)])),
            Err(ArrangementError::TooManyNotes)
        );
    }

    #[test]
    fn remove_and_remove_track() {
        let mut a = Arrangement::new();
        a.add(clip(0, vec![])).unwrap_or_default();
        a.add(Clip::new(t(3), 0, BAR, vec![]).unwrap_or_else(|_| unreachable!()))
            .unwrap_or_default();
        assert_eq!(a.remove_track(t(3)), 1);
        assert!(a.remove(0).is_ok());
        assert!(a.is_empty());
        assert_eq!(a.remove(0), Err(ArrangementError::NoSuchClip));
        assert_eq!(a.end_tick(), 0);
    }

    #[test]
    fn automation_is_written_replaced_and_cleared() {
        use crate::params::ParamId;
        let p = |tick, value| AutoPoint { tick, value };
        let cutoff = AutoTarget::Synth(ParamId::Cutoff);
        let mut a = Arrangement::new();
        a.write_automation(t(1), cutoff, &[p(10, 500.0), p(0, 1e9), p(10, 600.0)])
            .unwrap_or_else(|e| unreachable!("{e}"));
        let lane = &a.lanes()[0];
        assert_eq!(lane.points.len(), 2, "ordenados y sin ticks repetidos");
        assert!(
            (lane.points[0].value - 20_000.0).abs() < 1e-3,
            "saneado al rango"
        );
        assert!(
            (lane.points[1].value - 600.0).abs() < 1e-3,
            "gana el último"
        );
        a.write_automation(t(1), cutoff, &[p(5, 300.0), p(20, 400.0)])
            .unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(a.point_count(), 3);
        assert_eq!(
            a.write_automation(t(1), cutoff, &[p(STUDIO_MAX_TICKS + 1, 1.0)]),
            Err(ArrangementError::OutOfRange)
        );
        assert!(!a.is_blank());
        assert_eq!(a.clear_automation(t(1)), 1);
        assert!(a.is_blank());
    }

    #[test]
    fn remap_moves_and_drops() {
        let mut a = Arrangement::new();
        a.add(Clip::new(t(5), 0, BAR, vec![]).unwrap_or_else(|_| unreachable!()))
            .unwrap_or_default();
        a.add(Clip::new(t(6), 0, BAR, vec![]).unwrap_or_else(|_| unreachable!()))
            .unwrap_or_default();
        a.remap_tracks(|tr| (tr == t(5)).then(|| t(0)));
        assert_eq!(a.clips().len(), 1);
        assert_eq!(a.get(0).map(Clip::track), Some(t(0)));
    }
}
