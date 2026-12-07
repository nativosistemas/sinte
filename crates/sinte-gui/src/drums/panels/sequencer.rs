//! Módulo SEQUENCER: SEQ, PLAY/STOP, CLEAR, COPY, PASTE, selector de patrón 1–16 y las
//! perillas TEMPO, SWING y ACCENT (FR-930, FR-935).

use super::{DrumStore, Hit, edited_pattern, knob_hit, show_knob, toggle};
use crate::layout::drums::{PATTERN, SEQ_KNOBS, SEQUENCER, transport_button};
use crate::layout::{DesignRect, Layout};
use crate::theme::{ACCENT_FILTER, ACCENT_OSC, FONT_SMALL, TEXT_DIM};
use crate::widgets::button::{Button, Glyph};
use crate::widgets::frame;
use crate::widgets::paint::text;
use crate::widgets::segmented::Segmented;
use egui::{Align2, Ui};
use sinte_core::drums::{DrumParamId, DrumShared, PatternRows};

/// Rótulos del selector de patrón.
const PATTERN_LABELS: [&str; 16] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
];
/// Perillas del secuenciador, de izquierda a derecha.
const KNOBS: [(DrumParamId, &str); 3] = [
    (DrumParamId::Tempo, "TEMPO"),
    (DrumParamId::Swing, "SWING"),
    (DrumParamId::Accent, "ACCENT"),
];

/// Estado de la GUI que no vive en el motor.
#[derive(Debug, Default)]
pub struct SequencerState {
    /// Patrón copiado con COPY (no se guarda en el preset).
    pub clipboard: Option<PatternRows>,
}

/// Opciones de presentación.
#[derive(Debug, Clone, Copy, Default)]
pub struct SequencerView {
    /// El anfitrión marca el tempo y el transporte (plugin, FR-933).
    pub host_transport: bool,
}

fn knob_cell(index: usize) -> DesignRect {
    SEQ_KNOBS.column(u8::try_from(index).unwrap_or(0), 3)
}

/// Dibuja el módulo y atiende sus controles.
pub fn show(
    ui: &Ui,
    layout: &Layout,
    shared: &DrumShared,
    state: &mut SequencerState,
    view: SequencerView,
) {
    frame::module(
        ui.painter(),
        layout,
        SEQUENCER,
        Some("SEQUENCER"),
        ACCENT_FILTER,
    );
    let store = &shared.params;
    toggle(
        ui,
        layout,
        store,
        DrumParamId::Seq,
        transport_button(0),
        "SEQ",
        ACCENT_FILTER,
    );
    play_button(ui, layout, shared, view);
    edit_buttons(ui, layout, shared, state);
    pattern_selector(ui, layout, shared);
    for (index, (param, label)) in KNOBS.into_iter().enumerate() {
        let label = if view.host_transport && param == DrumParamId::Tempo {
            "TEMPO · HOST"
        } else {
            label
        };
        show_knob(
            ui,
            layout,
            store,
            param,
            label,
            knob_cell(index),
            ACCENT_FILTER,
        );
    }
}

fn play_button(ui: &Ui, layout: &Layout, shared: &DrumShared, view: SequencerView) {
    let playing = shared.play_requested();
    let (glyph, active) = if view.host_transport {
        (Glyph::Text("HOST"), None)
    } else if playing {
        (Glyph::Text("STOP"), Some(ACCENT_FILTER))
    } else {
        (Glyph::Text("PLAY"), None)
    };
    let button = Button {
        active,
        enabled: !view.host_transport,
        ..Button::new("play", transport_button(1), glyph)
    };
    if button.show(ui, layout) {
        shared.request_play(!playing);
    }
}

fn edit_buttons(ui: &Ui, layout: &Layout, shared: &DrumShared, state: &mut SequencerState) {
    let pattern = edited_pattern(shared);
    if Button::new("clear", transport_button(2), Glyph::Text("CLEAR")).show(ui, layout) {
        shared.bank.set_pattern(pattern, PatternRows::default());
    }
    if Button::new("copy", transport_button(3), Glyph::Text("COPY")).show(ui, layout) {
        state.clipboard = Some(shared.bank.pattern(pattern));
    }
    let paste = Button {
        enabled: state.clipboard.is_some(),
        ..Button::new("paste", transport_button(4), Glyph::Text("PASTE"))
    };
    if paste.show(ui, layout)
        && let Some(rows) = state.clipboard
    {
        shared.bank.set_pattern(pattern, rows);
    }
}

fn pattern_selector(ui: &Ui, layout: &Layout, shared: &DrumShared) {
    let store: &DrumStore = &shared.params;
    let selected = edited_pattern(shared);
    let selector = Segmented {
        id: "pattern",
        rect: PATTERN,
        options: &PATTERN_LABELS,
        accent: ACCENT_OSC,
    };
    let index = u8::try_from(selected.get()).unwrap_or(0);
    if let Some(index) = selector.show(ui, layout, index) {
        // Índice 0..16 siempre válido.
        let _ = store.set(DrumParamId::Pattern, f32::from(index));
    }
    let sounding = shared.now_pattern();
    if shared.now_step().is_some() && sounding != selected {
        let caption = format!("suena {} · espera {}", sounding.number(), selected.number());
        text(
            ui.painter(),
            layout,
            (PATTERN.x, PATTERN.bottom() + 9.0),
            Align2::LEFT_CENTER,
            caption,
            FONT_SMALL,
            TEXT_DIM,
        );
    }
}

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    let mut hits: Vec<Hit> = vec![
        (DrumParamId::Seq.key(), transport_button(0)),
        ("play", transport_button(1)),
        ("clear", transport_button(2)),
        ("copy", transport_button(3)),
        ("paste", transport_button(4)),
        (DrumParamId::Pattern.key(), PATTERN),
    ];
    hits.extend(
        KNOBS
            .iter()
            .enumerate()
            .map(|(i, (param, _))| knob_hit(*param, knob_cell(i))),
    );
    hits
}
