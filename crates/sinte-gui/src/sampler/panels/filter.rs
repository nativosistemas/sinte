//! Módulo FILTER: modo (LP · BP · HP), CUTOFF, RESO, ENV AMT, KEY TRK y la envolvente del
//! filtro, con las mismas etiquetas que Sinte.

use super::{Hit, SamplerKnob, SamplerStore, choice_hit, knob_hits, show_choice, show_knobs};
use crate::layout::Layout;
use crate::layout::sampler::FILTER;
use crate::panels::filter::TYPE_NAMES;
use crate::theme::ACCENT_FILTER;
use crate::widgets::frame;
use egui::Ui;
use sinte_core::sampler::SamplerParamId as P;

/// Perillas del módulo.
pub const KNOBS: [SamplerKnob; 8] = [
    SamplerKnob::new(P::Cutoff, "CUTOFF"),
    SamplerKnob::new(P::Resonance, "RESO"),
    SamplerKnob::new(P::FilterEnvAmount, "ENV AMT"),
    SamplerKnob::new(P::KeyTrack, "KEY TRK"),
    SamplerKnob::new(P::FilterAttack, "ATTACK"),
    SamplerKnob::new(P::FilterDecay, "DECAY"),
    SamplerKnob::new(P::FilterSustain, "SUSTAIN"),
    SamplerKnob::new(P::FilterRelease, "RELEASE"),
];

/// Dibuja el módulo y procesa sus controles.
pub fn show(ui: &Ui, layout: &Layout, store: &SamplerStore) {
    frame::module(ui.painter(), layout, FILTER, Some("FILTER"), ACCENT_FILTER);
    show_choice(ui, layout, store, P::FilterType, &TYPE_NAMES, ACCENT_FILTER);
    show_knobs(ui, layout, store, &KNOBS, ACCENT_FILTER);
}

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    let mut hits = vec![choice_hit(P::FilterType)];
    hits.extend(knob_hits(&KNOBS));
    hits
}
