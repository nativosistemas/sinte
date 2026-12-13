//! Módulos del panel del sampler, en el orden del flujo de señal (FR-1450). Cada módulo expone
//! `hit_rects()` para los tests comunes de la rejilla. Las posiciones salen de
//! [`crate::layout::sampler::param_cell`]; los controles son los widgets genéricos sobre
//! `ParamTable` (perilla y control segmentado), los mismos de Sinte y Drums.

pub mod amp;
pub mod effects;
pub mod filter;
pub mod output;
pub mod playback;
pub mod sample;

use crate::layout::Layout;
use crate::layout::sampler::param_cell;
use crate::widgets::knob::{self, Knob};
use crate::widgets::segmented::Segmented;
use egui::{Color32, Ui};
use sinte_core::ParamStoreOf;
use sinte_core::sampler::SamplerParamId;

pub use crate::panels::Hit;

/// Almacén de parámetros del sampler.
pub type SamplerStore = ParamStoreOf<SamplerParamId>;

/// Perilla del sampler: parámetro y etiqueta.
pub type SamplerKnob = Knob<SamplerParamId>;

/// Dibuja las perillas `knobs`, cada una en su hueco del layout.
pub fn show_knobs(
    ui: &Ui,
    layout: &Layout,
    store: &SamplerStore,
    knobs: &[SamplerKnob],
    accent: Color32,
) {
    for k in knobs {
        k.show(ui, layout, store, param_cell(k.param), accent);
    }
}

/// Zonas interactivas de las perillas `knobs`, con la clave del parámetro como nombre.
pub fn knob_hits(knobs: &[SamplerKnob]) -> Vec<Hit> {
    knobs
        .iter()
        .map(|k| (k.param.key(), knob::hit_rect(param_cell(k.param))))
        .collect()
}

/// Control segmentado de un parámetro de elección, en su hueco del layout.
pub fn show_choice(
    ui: &Ui,
    layout: &Layout,
    store: &SamplerStore,
    param: SamplerParamId,
    options: &[&'static str],
    accent: Color32,
) {
    let selector = Segmented {
        id: param.key(),
        rect: param_cell(param),
        options,
        accent,
    };
    let value = store.get(param);
    let selected = (0..=u8::MAX)
        .take(options.len())
        .find(|i| (f32::from(*i) - value).abs() < 0.5)
        .unwrap_or(0);
    if let Some(index) = selector.show(ui, layout, selected) {
        // Índice siempre válido: el store solo rechaza valores no finitos.
        let _ = store.set(param, f32::from(index));
    }
}

/// Zona interactiva de un control segmentado.
pub fn choice_hit(param: SamplerParamId) -> Hit {
    (param.key(), param_cell(param))
}
