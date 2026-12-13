//! Módulo PLAYBACK: ROOT, TRANSPOSE, FINE, START y END. MODE y los controles del loop llegan
//! con la Historia 4 (sus huecos ya están reservados en el layout).

use super::{Hit, SamplerKnob, SamplerStore, knob_hits, show_knobs};
use crate::layout::Layout;
use crate::layout::sampler::PLAYBACK;
use crate::theme::ACCENT_OSC;
use crate::widgets::frame;
use egui::Ui;
use sinte_core::sampler::SamplerParamId as P;

/// Perillas del módulo.
pub const KNOBS: [SamplerKnob; 5] = [
    SamplerKnob::new(P::Root, "ROOT"),
    SamplerKnob::new(P::Transpose, "TRANSPOSE"),
    SamplerKnob::new(P::Fine, "FINE"),
    SamplerKnob::new(P::Start, "START"),
    SamplerKnob::new(P::End, "END"),
];

/// Dibuja el módulo y procesa sus controles.
pub fn show(ui: &Ui, layout: &Layout, store: &SamplerStore) {
    frame::module(ui.painter(), layout, PLAYBACK, Some("PLAYBACK"), ACCENT_OSC);
    show_knobs(ui, layout, store, &KNOBS, ACCENT_OSC);
}

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    knob_hits(&KNOBS)
}
