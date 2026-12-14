//! Módulo EFFECTS: CHORUS (OFF · I · II · I+II), DELAY y REVERB, con las etiquetas de Sinte.

use super::{Hit, SamplerKnob, SamplerStore, choice_hit, knob_hits, show_choice, show_knobs};
use crate::layout::Layout;
use crate::layout::sampler::EFFECTS;
use crate::panels::effects::CHORUS_NAMES;
use crate::theme::ACCENT_FX;
use crate::widgets::frame;
use egui::Ui;
use sinte_core::sampler::SamplerParamId as P;

/// Perillas del módulo.
pub const KNOBS: [SamplerKnob; 6] = [
    SamplerKnob::new(P::DelayTime, "TIME"),
    SamplerKnob::new(P::DelayFeedback, "FEEDBACK"),
    SamplerKnob::new(P::DelayMix, "MIX"),
    SamplerKnob::new(P::ReverbSize, "SIZE"),
    SamplerKnob::new(P::ReverbDamp, "DAMP"),
    SamplerKnob::new(P::ReverbMix, "MIX"),
];

/// Dibuja el módulo y procesa sus controles.
pub fn show(ui: &Ui, layout: &Layout, store: &SamplerStore) {
    frame::module(ui.painter(), layout, EFFECTS, Some("EFFECTS"), ACCENT_FX);
    show_choice(ui, layout, store, P::ChorusMode, &CHORUS_NAMES, ACCENT_FX);
    show_knobs(ui, layout, store, &KNOBS, ACCENT_FX);
}

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    let mut hits = vec![choice_hit(P::ChorusMode)];
    hits.extend(knob_hits(&KNOBS));
    hits
}
