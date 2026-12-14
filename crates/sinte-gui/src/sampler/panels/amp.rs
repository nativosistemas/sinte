//! Módulo AMP: envolvente de amplitud (ATTACK · DECAY · SUSTAIN · RELEASE) y VELOCITY.

use super::{Hit, SamplerKnob, SamplerStore, knob_hits, show_knobs};
use crate::layout::Layout;
use crate::layout::sampler::AMP;
use crate::theme::ACCENT_AMP;
use crate::widgets::frame;
use egui::Ui;
use sinte_core::sampler::SamplerParamId as P;

/// Perillas del módulo (mismas etiquetas que AMP ENV de Sinte).
pub const KNOBS: [SamplerKnob; 5] = [
    SamplerKnob::new(P::Attack, "ATTACK"),
    SamplerKnob::new(P::Decay, "DECAY"),
    SamplerKnob::new(P::Sustain, "SUSTAIN"),
    SamplerKnob::new(P::Release, "RELEASE"),
    SamplerKnob::new(P::Velocity, "VELOCITY"),
];

/// Dibuja el módulo y procesa sus controles.
pub fn show(ui: &Ui, layout: &Layout, store: &SamplerStore) {
    frame::module(ui.painter(), layout, AMP, Some("AMP"), ACCENT_AMP);
    show_knobs(ui, layout, store, &KNOBS, ACCENT_AMP);
}

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    knob_hits(&KNOBS)
}
