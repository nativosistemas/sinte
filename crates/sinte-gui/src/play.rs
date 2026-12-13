//! Entrada de notas del panel: teclado del ordenador, teclado en pantalla y HOLD.
//!
//! Lo comparten Sinte y el sampler (spec 014): cada uno le da la geometría del teclado en su
//! lienzo ([`PadGeometry`]) y el destino de las notas.

use crate::hold::Hold;
use crate::keyboard::{KeyAction, KeyboardState};
use crate::layout::Layout;
use crate::pad::{PadGeometry, PadState};
use crate::theme::ACCENT_OSC;
use crate::widgets::button::{Button, Glyph};
use egui::{Event, Key, Sense, Ui};
use sinte_core::{Note, NoteEvent, NoteSink};

/// Velocidad fija de las notas del teclado del ordenador.
const KEYBOARD_VELOCITY: u8 = 100;

/// Semitonos (relativos al C de `octave`) de las notas que caen dentro del teclado en pantalla.
pub fn lit_semitones(octave: u8, notes: impl Iterator<Item = Note>) -> Vec<u8> {
    let base = (u16::from(octave) + 1) * 12;
    notes
        .filter_map(|note| u8::try_from(u16::from(note.value()).checked_sub(base)?).ok())
        .collect()
}

/// Estado de la entrada de notas.
#[derive(Debug)]
pub struct PlayInput {
    geometry: PadGeometry,
    keyboard: KeyboardState,
    pad: PadState,
    hold: Hold,
    focused: bool,
}

impl PlayInput {
    /// Entrada con el teclado en pantalla en `geometry`.
    pub fn new(geometry: PadGeometry) -> Self {
        Self {
            geometry,
            keyboard: KeyboardState::default(),
            pad: PadState::default(),
            hold: Hold::default(),
            focused: true,
        }
    }

    /// HOLD sigue el modo de voces: al cambiarlo se sueltan las notas retenidas.
    pub fn sync_poly(&mut self, notes: &mut dyn NoteSink, poly: bool) {
        for event in self.hold.set_poly(poly) {
            send_raw(notes, event);
        }
    }

    fn send(&mut self, notes: &mut dyn NoteSink, event: NoteEvent) {
        for event in self.hold.filter(event).into_iter().flatten() {
            send_raw(notes, event);
        }
    }

    /// Atiende el teclado del ordenador. Con `typing` (se escribe un nombre) las teclas no tocan.
    pub fn handle_keyboard(&mut self, ui: &Ui, notes: &mut dyn NoteSink, typing: bool) {
        let (events, focused) =
            ui.input(|i| (i.events.clone(), i.viewport().focused.unwrap_or(true)));
        if self.focused && !focused {
            self.release_inputs(notes);
        }
        self.focused = focused;
        for event in events {
            let Event::Key {
                key,
                physical_key,
                pressed,
                repeat,
                ..
            } = event
            else {
                continue;
            };
            if repeat || (pressed && (typing || ui.ctx().text_edit_focused())) {
                continue;
            }
            if key == Key::Space {
                if pressed {
                    self.toggle_hold(notes);
                }
                continue;
            }
            let action = self.keyboard.on_key(physical_key.unwrap_or(key), pressed);
            self.apply(notes, action);
        }
    }

    /// Al perder el foco se sueltan las notas pulsadas; con HOLD la retenida sigue sonando.
    fn release_inputs(&mut self, notes: &mut dyn NoteSink) {
        if self.hold.enabled() {
            let held: Vec<_> = self.keyboard.held_notes().chain(self.pad.held()).collect();
            for note in held {
                self.send(notes, NoteEvent::NoteOff { note });
            }
        } else {
            self.send(notes, NoteEvent::AllNotesOff);
        }
        self.keyboard.release_all();
        self.pad.reset();
    }

    /// Suelta todo: teclas, pad y notas retenidas por HOLD (al cerrar el editor del plugin).
    pub fn release_all(&mut self, notes: &mut dyn NoteSink) {
        let held: Vec<_> = self.keyboard.held_notes().chain(self.pad.held()).collect();
        for note in held {
            send_raw(notes, NoteEvent::NoteOff { note });
        }
        for event in self.hold.set_enabled(false) {
            send_raw(notes, event);
        }
        self.keyboard.release_all();
        self.pad.reset();
    }

    fn toggle_hold(&mut self, notes: &mut dyn NoteSink) {
        for event in self.hold.toggle() {
            send_raw(notes, event);
        }
        tracing::debug!(event = "hold_changed", enabled = self.hold.enabled());
    }

    fn apply(&mut self, notes: &mut dyn NoteSink, action: Option<KeyAction>) {
        match action {
            Some(KeyAction::NoteOn(note)) => {
                self.send(notes, NoteEvent::note_on(note, KEYBOARD_VELOCITY));
            }
            Some(KeyAction::NoteOff(note)) => self.send(notes, NoteEvent::NoteOff { note }),
            Some(KeyAction::Octave(octave)) => {
                tracing::debug!(event = "octave_changed", octave);
            }
            None => {}
        }
    }

    /// Teclado en pantalla: teclas, octava y HOLD.
    pub fn show(&mut self, ui: &Ui, layout: &Layout, notes: &mut dyn NoteSink) {
        self.pad_keys(ui, layout, notes);
        let octave = self.keyboard.octave();
        let held = self.keyboard.held_notes().chain(self.pad.held());
        let lit = lit_semitones(octave, held.chain(self.hold.latched()));
        self.geometry
            .paint(ui.painter(), layout, octave, &|s| lit.contains(&s));
        self.pad_buttons(ui, layout, notes);
    }

    fn pad_keys(&mut self, ui: &Ui, layout: &Layout, notes: &mut dyn NoteSink) {
        let octave = self.keyboard.octave();
        let geometry = self.geometry;
        let response = ui.interact(
            geometry.keys().to_screen(layout),
            ui.scope_id().with("note_pad"),
            Sense::click_and_drag(),
        );
        let target = if response.is_pointer_button_down_on() {
            response
                .interact_pointer_pos()
                .and_then(|p| {
                    let (x, y) = layout.to_design(p);
                    geometry.semitone_at(x, y)
                })
                .and_then(|semitone| crate::pad::pad_note(octave, semitone))
        } else {
            None
        };
        for event in self.pad.update(target).into_iter().flatten() {
            self.send(notes, event);
        }
    }

    fn pad_buttons(&mut self, ui: &Ui, layout: &Layout, notes: &mut dyn NoteSink) {
        let g = self.geometry;
        if Button::new("octave_down", g.octave_down(), Glyph::Minus).show(ui, layout) {
            let action = self.keyboard.octave_down();
            self.apply(notes, action);
        }
        if Button::new("octave_up", g.octave_up(), Glyph::Plus).show(ui, layout) {
            let action = self.keyboard.octave_up();
            self.apply(notes, action);
        }
        let hold = Button {
            active: self.hold.enabled().then_some(ACCENT_OSC),
            ..Button::new("hold", g.hold_button(), Glyph::Text("HOLD (espacio)"))
        };
        if hold.show(ui, layout) {
            self.toggle_hold(notes);
        }
    }
}

fn send_raw(notes: &mut dyn NoteSink, event: NoteEvent) {
    if notes.send(event).is_err() {
        tracing::debug!(event = "gui_note_dropped", ?event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_keys_are_relative_to_the_base_octave() {
        let notes = [59, 60, 61, 96, 127].map(|v| Note::new(v).unwrap());
        // Octava 4 ⇒ C4 = 60 es el semitono 0; lo que queda por debajo se descarta.
        assert_eq!(lit_semitones(4, notes.into_iter()), [0, 1, 36, 67]);
    }
}
