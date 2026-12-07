//! Rejilla de pasos: una fila por pista con su nombre, su tecla, MUTE, SOLO y 16 pasos
//! (FR-931). Un clic en un paso avanza apagado → normal → acento → apagado.

use super::{DrumStore, Hit, edited_pattern, toggle};
use crate::drums::keys::key_label;
use crate::layout::Layout;
use crate::layout::drums::{GRID, grid_row, mute_button, solo_button, step_cell, track_label};
use crate::theme::{
    ACCENT_AMP, ACCENT_OSC, DRUM_TRACK_ACCENTS, FONT_LABEL, FONT_VALUE, TEXT, TEXT_DIM,
};
use crate::widgets::frame;
use crate::widgets::paint::text;
use crate::widgets::step::StepCell;
use egui::{Align2, Ui};
use sinte_core::drums::{DrumParamId, DrumShared, StepIndex, Track};

/// Dibuja la rejilla y atiende sus clics.
pub fn show(ui: &Ui, layout: &Layout, shared: &DrumShared) {
    frame::module(ui.painter(), layout, GRID, Some("PATTERN"), ACCENT_OSC);
    let pattern = edited_pattern(shared);
    let playing = (shared.now_pattern() == pattern)
        .then(|| shared.now_step())
        .flatten();
    for track in Track::ALL {
        let row = track.index();
        let accent = DRUM_TRACK_ACCENTS.get(row).copied().unwrap_or(ACCENT_OSC);
        paint_label(ui, layout, track);
        toggles(ui, layout, &shared.params, track);
        for step in StepIndex::all() {
            let cell = StepCell {
                rect: step_cell(row, step.get()),
                step: shared.bank.step(pattern, track, step),
                accent,
                playing: playing == Some(step),
            };
            if cell.show(ui, layout, (row, step.get())) {
                shared.bank.set_step(pattern, track, step, cell.step.next());
            }
        }
    }
}

fn paint_label(ui: &Ui, layout: &Layout, track: Track) {
    let (x, y) = track_label(track.index());
    let painter = ui.painter();
    text(
        painter,
        layout,
        (x, y),
        Align2::LEFT_CENTER,
        track.label(),
        FONT_LABEL,
        TEXT,
    );
    let key_x = x + 62.0;
    text(
        painter,
        layout,
        (key_x, y),
        Align2::LEFT_CENTER,
        key_label(track),
        FONT_VALUE,
        TEXT_DIM,
    );
}

fn toggles(ui: &Ui, layout: &Layout, store: &DrumStore, track: Track) {
    let row = track.index();
    toggle(
        ui,
        layout,
        store,
        DrumParamId::mute(track),
        mute_button(row),
        "M",
        ACCENT_AMP,
    );
    toggle(
        ui,
        layout,
        store,
        DrumParamId::solo(track),
        solo_button(row),
        "S",
        ACCENT_OSC,
    );
}

/// Zonas interactivas: MUTE y SOLO de cada pista y los 128 pasos.
pub fn hit_rects() -> Vec<Hit> {
    let mut hits = Vec::new();
    for track in Track::ALL {
        let row = track.index();
        hits.push((DrumParamId::mute(track).key(), mute_button(row)));
        hits.push((DrumParamId::solo(track).key(), solo_button(row)));
        for step in 0..16 {
            hits.push(("step", step_cell(row, step)));
        }
        debug_assert!(GRID.contains_rect(&grid_row(row)));
    }
    hits
}
