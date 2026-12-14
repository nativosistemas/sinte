//! Módulo OUTPUT: VOLUME, PAN y el medidor de nivel de salida (el mismo de Sinte).

use super::{Hit, SamplerKnob, SamplerStore, knob_hits, show_knobs};
use crate::layout::Layout;
use crate::layout::sampler::{METER, OUTPUT};
use crate::panels::output::paint_meter;
use crate::theme::ACCENT_AMP;
use crate::widgets::frame;
use egui::Ui;
use sinte_core::sampler::SamplerParamId as P;

/// Perillas del módulo.
pub const KNOBS: [SamplerKnob; 2] = [
    SamplerKnob::new(P::Volume, "VOLUME"),
    SamplerKnob::new(P::Pan, "PAN"),
];

/// Dibuja el módulo y procesa sus controles. `levels` son los niveles lineales `(L, R)`.
pub fn show(ui: &Ui, layout: &Layout, store: &SamplerStore, levels: [f32; 2]) {
    frame::module(ui.painter(), layout, OUTPUT, Some("OUTPUT"), ACCENT_AMP);
    show_knobs(ui, layout, store, &KNOBS, ACCENT_AMP);
    paint_meter(ui.painter(), layout, METER, levels);
}

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    knob_hits(&KNOBS)
}
