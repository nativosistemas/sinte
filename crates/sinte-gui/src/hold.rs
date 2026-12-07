//! HOLD (notas retenidas): al soltar la tecla la nota sigue sonando.
//!
//! **MONO**: cada Note On retiene su nota hasta que:
//! - se toca otra nota (la nueva la reemplaza en legato: Note On nuevo y luego Note Off viejo),
//! - se vuelve a tocar la misma nota (la apaga), o
//! - se desactiva HOLD.
//!
//! **POLY** (spec 003): "latch" de acordes. Cada nota tocada se añade a las retenidas; volver a
//! tocar una retenida la apaga; desactivar HOLD (o cambiar de modo) las suelta todas.
//!
//! Los Note Off de notas retenidas se descartan; los de otras notas (pulsadas antes de activar
//! HOLD o ya reemplazadas) pasan tal cual: el motor ignora los de notas que no suenan.

use sinte_core::{Note, NoteEvent};

/// Filtro de eventos que implementa HOLD. Vive en el hilo de la GUI (puede reservar).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hold {
    enabled: bool,
    poly: bool,
    latched: Vec<Note>,
}

impl Hold {
    /// ¿HOLD activo?
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    /// Notas retenidas.
    pub fn latched(&self) -> impl Iterator<Item = Note> + '_ {
        self.latched.iter().copied()
    }

    /// Note Off de todas las notas retenidas (y las olvida).
    fn release_latched(&mut self) -> Vec<NoteEvent> {
        self.latched
            .drain(..)
            .map(|note| NoteEvent::NoteOff { note })
            .collect()
    }

    /// Activa o desactiva HOLD. Al desactivarlo devuelve los Note Off de las retenidas.
    pub fn set_enabled(&mut self, enabled: bool) -> Vec<NoteEvent> {
        self.enabled = enabled;
        if enabled {
            Vec::new()
        } else {
            self.release_latched()
        }
    }

    /// Alterna HOLD (ver [`Hold::set_enabled`]).
    pub fn toggle(&mut self) -> Vec<NoteEvent> {
        self.set_enabled(!self.enabled)
    }

    /// Informa del modo de voces. Si cambia, suelta las notas retenidas.
    pub fn set_poly(&mut self, poly: bool) -> Vec<NoteEvent> {
        if poly == self.poly {
            return Vec::new();
        }
        self.poly = poly;
        self.release_latched()
    }

    fn is_latched(&self, note: Note) -> bool {
        self.latched.contains(&note)
    }

    /// Traduce un evento de entrada en los eventos a enviar al motor, en orden.
    pub fn filter(&mut self, event: NoteEvent) -> [Option<NoteEvent>; 2] {
        if !self.enabled {
            return [Some(event), None];
        }
        match event {
            NoteEvent::NoteOn { note, .. } if self.is_latched(note) => {
                self.latched.retain(|n| *n != note);
                [Some(NoteEvent::NoteOff { note }), None]
            }
            NoteEvent::NoteOn { note, .. } if self.poly => {
                self.latched.push(note);
                [Some(event), None]
            }
            NoteEvent::NoteOn { note, .. } => {
                let previous = self.latched.pop();
                self.latched.push(note);
                [
                    Some(event),
                    previous.map(|note| NoteEvent::NoteOff { note }),
                ]
            }
            NoteEvent::NoteOff { note } if self.is_latched(note) => [None, None],
            NoteEvent::NoteOff { .. } => [Some(event), None],
            NoteEvent::AllNotesOff => {
                self.latched.clear();
                [Some(event), None]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(v: u8) -> Note {
        Note::new(v).unwrap()
    }

    fn on(v: u8) -> NoteEvent {
        NoteEvent::note_on(n(v), 100)
    }

    fn off(v: u8) -> NoteEvent {
        NoteEvent::NoteOff { note: n(v) }
    }

    fn latched(h: &Hold) -> Vec<Note> {
        h.latched().collect()
    }

    #[test]
    fn disabled_passes_everything() {
        let mut h = Hold::default();
        assert_eq!(h.filter(on(60)), [Some(on(60)), None]);
        assert_eq!(h.filter(off(60)), [Some(off(60)), None]);
        assert_eq!(latched(&h), Vec::<Note>::new());
    }

    #[test]
    fn release_is_swallowed_while_holding() {
        let mut h = Hold::default();
        h.set_enabled(true);
        assert_eq!(h.filter(on(60)), [Some(on(60)), None]);
        assert_eq!(h.filter(off(60)), [None, None]);
        assert_eq!(latched(&h), [n(60)]);
    }

    #[test]
    fn mono_new_note_replaces_held_one_legato() {
        let mut h = Hold::default();
        h.set_enabled(true);
        h.filter(on(60));
        assert_eq!(h.filter(on(64)), [Some(on(64)), Some(off(60))]);
        // El Note Off físico de la nota reemplazada pasa (el motor lo ignora).
        assert_eq!(h.filter(off(60)), [Some(off(60)), None]);
        assert_eq!(latched(&h), [n(64)]);
    }

    #[test]
    fn same_note_again_stops_it() {
        let mut h = Hold::default();
        h.set_enabled(true);
        h.filter(on(60));
        assert_eq!(h.filter(on(60)), [Some(off(60)), None]);
        assert_eq!(latched(&h), Vec::<Note>::new());
        assert_eq!(h.filter(off(60)), [Some(off(60)), None]);
    }

    #[test]
    fn disabling_releases_the_held_notes() {
        let mut h = Hold::default();
        h.set_enabled(true);
        h.filter(on(60));
        assert_eq!(h.toggle(), [off(60)]);
        assert!(!h.enabled());
        assert_eq!(h.toggle(), Vec::<NoteEvent>::new());
        assert!(h.enabled());
    }

    #[test]
    fn all_notes_off_clears() {
        let mut h = Hold::default();
        h.set_enabled(true);
        h.filter(on(60));
        assert_eq!(
            h.filter(NoteEvent::AllNotesOff),
            [Some(NoteEvent::AllNotesOff), None]
        );
        assert_eq!(latched(&h), Vec::<Note>::new());
    }

    #[test]
    fn poly_latches_a_chord_and_toggles_notes() {
        let mut h = Hold::default();
        assert_eq!(h.set_poly(true), Vec::<NoteEvent>::new());
        h.set_enabled(true);
        for v in [60, 64, 67] {
            assert_eq!(h.filter(on(v)), [Some(on(v)), None]);
            assert_eq!(h.filter(off(v)), [None, None]);
        }
        assert_eq!(latched(&h), [n(60), n(64), n(67)]);
        // Volver a tocar 64 la quita del acorde.
        assert_eq!(h.filter(on(64)), [Some(off(64)), None]);
        assert_eq!(latched(&h), [n(60), n(67)]);
        assert_eq!(h.toggle(), [off(60), off(67)]);
    }

    #[test]
    fn changing_mode_releases_latched_notes() {
        let mut h = Hold::default();
        h.set_poly(true);
        h.set_enabled(true);
        h.filter(on(60));
        h.filter(on(64));
        assert_eq!(
            h.set_poly(true),
            Vec::<NoteEvent>::new(),
            "sin cambio, nada"
        );
        assert_eq!(h.set_poly(false), [off(60), off(64)]);
        assert!(h.enabled(), "HOLD sigue activo");
        assert_eq!(latched(&h), Vec::<Note>::new());
    }
}
