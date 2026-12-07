//! Módulos del panel de la caja, en el orden del flujo de señal (FR-930): SEQUENCER y OUTPUT
//! arriba, la rejilla de pasos (con MUTE y SOLO por pista) y las columnas de instrumentos.
//! Cada módulo expone `hit_rects()` para los tests comunes de la rejilla.

pub mod grid;
pub mod instruments;
pub mod output;
pub mod sequencer;

use crate::layout::{DesignRect, Layout};
use crate::widgets::button::{Button, Glyph};
use crate::widgets::knob::{self, Knob};
use egui::{Color32, Ui};
use sinte_core::ParamStoreOf;
use sinte_core::drums::{DrumParamId, DrumShared, PatternIndex};

pub use crate::panels::Hit;

/// Perilla de la caja.
pub type DrumKnob = Knob<DrumParamId>;

/// Almacén de parámetros de la caja.
pub type DrumStore = ParamStoreOf<DrumParamId>;

/// Dibuja una perilla de `param` en `cell`.
pub fn show_knob(
    ui: &Ui,
    layout: &Layout,
    store: &DrumStore,
    param: DrumParamId,
    label: &'static str,
    cell: DesignRect,
    accent: Color32,
) {
    DrumKnob::new(param, label).show(ui, layout, store, cell, accent);
}

/// Zona interactiva de la perilla de `param` en `cell`, con la clave del parámetro como nombre.
pub fn knob_hit(param: DrumParamId, cell: DesignRect) -> Hit {
    (param.key(), knob::hit_rect(cell))
}

/// Botón conmutador ligado a un parámetro (SEQ, MUTE, SOLO).
pub fn toggle(
    ui: &Ui,
    layout: &Layout,
    store: &DrumStore,
    param: DrumParamId,
    rect: DesignRect,
    label: &'static str,
    accent: Color32,
) {
    let on = store.get(param) >= 0.5;
    let button = Button {
        active: on.then_some(accent),
        ..Button::new(param.key(), rect, Glyph::Text(label))
    };
    if button.show(ui, layout) {
        // 0 / 1 siempre válidos: el store solo rechaza valores no finitos.
        let _ = store.set(param, if on { 0.0 } else { 1.0 });
    }
}

/// Patrón que se edita en la rejilla: el elegido en PATTERN.
pub fn edited_pattern(shared: &DrumShared) -> PatternIndex {
    PatternIndex::from_number(shared.params.get(DrumParamId::Pattern) + 1.0)
}
