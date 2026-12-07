//! Columnas de instrumentos: los controles de sonido de cada pista (FR-902) y su LEVEL y PAN.

use super::{DrumStore, Hit, knob_hit, show_knob};
use crate::layout::Layout;
use crate::layout::drums::{instrument_cell, instrument_column};
use crate::theme::{ACCENT_OSC, DRUM_TRACK_ACCENTS};
use crate::widgets::frame;
use egui::Ui;
use sinte_core::drums::{DrumParamId, Track};

/// Índices de celda de LEVEL y PAN (última fila de la columna).
const LEVEL_CELL: usize = 100;
const PAN_CELL: usize = 101;

/// Controles de una columna con su celda.
fn controls(track: Track) -> impl Iterator<Item = (DrumParamId, usize)> {
    let sound = DrumParamId::sound(track)
        .iter()
        .copied()
        .enumerate()
        .map(|(i, id)| (id, i));
    sound.chain([
        (DrumParamId::level(track), LEVEL_CELL),
        (DrumParamId::pan(track), PAN_CELL),
    ])
}

/// Dibuja las 8 columnas.
pub fn show(ui: &Ui, layout: &Layout, store: &DrumStore) {
    for track in Track::ALL {
        let column = track.index();
        let accent = DRUM_TRACK_ACCENTS
            .get(column)
            .copied()
            .unwrap_or(ACCENT_OSC);
        frame::module(
            ui.painter(),
            layout,
            instrument_column(column),
            Some(track.label()),
            accent,
        );
        for (param, cell) in controls(track) {
            let label = param.spec().name;
            show_knob(
                ui,
                layout,
                store,
                param,
                label,
                instrument_cell(column, cell),
                accent,
            );
        }
    }
}

/// Zonas interactivas de las columnas.
pub fn hit_rects() -> Vec<Hit> {
    Track::ALL
        .into_iter()
        .flat_map(|track| {
            controls(track)
                .map(move |(param, cell)| knob_hit(param, instrument_cell(track.index(), cell)))
        })
        .collect()
}
