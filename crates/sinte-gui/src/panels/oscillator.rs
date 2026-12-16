//! Módulo OSCILLATOR: selector de forma de onda, INVERT y perillas de afinación y fase.

use super::{Hit, knob_hits, set_choice, show_knobs};
use crate::layout::{DesignRect, Layout, OSC, knob_row, top_zone};
use crate::theme::ACCENT_OSC;
use crate::widgets::button::{Button, Glyph};
use crate::widgets::frame;
use crate::widgets::knob::Knob;
use crate::widgets::segmented::Segmented;
use crate::widgets::wave_icon;
use egui::Ui;
use sinte_core::{ParamId, ParamSource, ParamStore, Waveform};

/// Alto de los controles de la zona superior (diseño).
const CONTROL_H: f32 = 32.0;
/// Ancho del selector de forma de onda (diseño).
const WAVES_W: f32 = 304.0;
/// Ancho del botón INVERT (diseño).
const INVERT_W: f32 = 72.0;
/// Tamaño del icono de forma de onda (diseño).
const ICON_SIZE: (f32, f32) = (22.0, 13.0);

const ZONE: DesignRect = top_zone(OSC);
const CONTROL_Y: f32 = ZONE.y + (ZONE.h - CONTROL_H) / 2.0;
/// Selector de forma de onda (diseño).
pub const WAVES: DesignRect = DesignRect::new(ZONE.x, CONTROL_Y, WAVES_W, CONTROL_H);
/// Botón INVERT (diseño).
pub const INVERT: DesignRect =
    DesignRect::new(ZONE.right() - INVERT_W, CONTROL_Y, INVERT_W, CONTROL_H);

/// Nombres de las formas de onda, en orden de índice.
const WAVE_NAMES: [&str; 8] = [
    "Sine",
    "Triangle",
    "Square",
    "Pulse",
    "Saw",
    "Noise",
    "Saw+Pulse",
    "Pluck",
];

/// Perillas del oscilador: afinación, fase, sub-oscilador, ancho de pulso (spec 012) y
/// tono de la cuerda pulsada (spec 021).
pub const KNOBS: [Knob; 9] = [
    Knob::new(ParamId::Coarse, "COARSE"),
    Knob::new(ParamId::Fine, "FINE"),
    Knob::new(ParamId::Detune, "DETUNE"),
    Knob::new(ParamId::PhaseOffset, "PHASE"),
    Knob::new(ParamId::StereoPhase, "ST PH"),
    Knob::new(ParamId::PhaseRand, "RAND"),
    Knob::new(ParamId::SubLevel, "SUB"),
    Knob::new(ParamId::PulseWidth, "PW"),
    Knob::new(ParamId::PluckTone, "TONE"),
];

/// Dibuja el módulo y procesa sus controles.
pub fn show(ui: &Ui, layout: &Layout, store: &ParamStore) {
    frame::module(ui.painter(), layout, OSC, Some("OSCILLATOR"), ACCENT_OSC);
    wave_selector(ui, layout, store);
    invert_toggle(ui, layout, store);
    show_knobs(ui, layout, store, knob_row(OSC), &KNOBS, ACCENT_OSC);
}

fn wave_selector(ui: &Ui, layout: &Layout, store: &ParamStore) {
    let selector = Segmented {
        id: "osc_wave",
        rect: WAVES,
        options: &WAVE_NAMES,
        accent: ACCENT_OSC,
    };
    let selected = store.snapshot().waveform.index();
    let size = (layout.len(ICON_SIZE.0), layout.len(ICON_SIZE.1));
    let clicked = selector.show_with(ui, layout, selected, true, |painter, rect, index, color| {
        if let Some(waveform) = Waveform::from_index(index) {
            let stroke = wave_icon::stroke(layout.len(1.8), color);
            wave_icon::paint(painter, rect, size, waveform, stroke);
        }
    });
    if let Some(index) = clicked {
        set_choice(store, ParamId::Waveform, index);
    }
}

fn invert_toggle(ui: &Ui, layout: &Layout, store: &ParamStore) {
    let on = store.get(ParamId::Invert) >= 0.5;
    let button = Button {
        active: on.then_some(ACCENT_OSC),
        ..Button::new("osc_invert", INVERT, Glyph::Text("INVERT"))
    };
    if button.show(ui, layout) {
        // 0 / 1 siempre válidos: el store solo rechaza valores no finitos.
        let _ = store.set(ParamId::Invert, if on { 0.0 } else { 1.0 });
    }
}

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    let mut hits = vec![
        (ParamId::Waveform.spec().name, WAVES),
        (ParamId::Invert.spec().name, INVERT),
    ];
    hits.extend(knob_hits(knob_row(OSC), &KNOBS));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_names_follow_the_parameter_order() {
        assert_eq!(WAVE_NAMES.len(), Waveform::ALL.len());
        for (name, waveform) in WAVE_NAMES.iter().zip(Waveform::ALL) {
            assert_eq!(*name, waveform.label());
        }
    }

    #[test]
    fn selector_and_invert_share_the_top_zone() {
        assert!(ZONE.contains_rect(&WAVES) && ZONE.contains_rect(&INVERT));
        const { assert!(WAVES.right() < INVERT.x) };
    }
}
