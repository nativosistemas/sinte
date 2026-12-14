//! Módulos de efectos (spec 006, 012): CHORUS (OFF · I · II · I+II), DELAY (TIME · FEEDBACK ·
//! MIX) y REVERB (SIZE · DAMP · MIX).

use super::{Hit, knob_hits, set_choice, show_knobs};
use crate::layout::{CHORUS, DELAY, DesignRect, Layout, REVERB, knob_row};
use crate::theme::ACCENT_FX;
use crate::widgets::frame;
use crate::widgets::knob::Knob;
use crate::widgets::segmented::Segmented;
use egui::Ui;
use sinte_core::{ParamId, ParamSource, ParamStore};

/// Alto del selector de modo del chorus (diseño).
const CHORUS_MODE_H: f32 = 32.0;
/// Selector de modo del chorus, centrado en su fila (diseño).
pub const CHORUS_MODES: DesignRect = {
    let row = knob_row(CHORUS);
    DesignRect::new(
        row.x + 8.0,
        row.y + (row.h - CHORUS_MODE_H) / 2.0,
        row.w - 16.0,
        CHORUS_MODE_H,
    )
};
/// Nombres de los modos, en orden de índice (también los usa el sampler).
pub const CHORUS_NAMES: [&str; 4] = ["OFF", "I", "II", "I+II"];

/// Ancho de la celda de cada perilla (diseño): las tres van centradas en el módulo.
const CELL_W: f32 = 104.0;

/// Un módulo de efecto.
#[derive(Debug, Clone, Copy)]
pub struct EffectPanel {
    /// Rectángulo del módulo.
    pub module: DesignRect,
    /// Título.
    pub title: &'static str,
    /// Perillas.
    pub knobs: [Knob; 3],
}

/// Delay estéreo.
pub const DELAY_FX: EffectPanel = EffectPanel {
    module: DELAY,
    title: "DELAY",
    knobs: [
        Knob::new(ParamId::DelayTime, "TIME"),
        Knob::new(ParamId::DelayFeedback, "FEEDBACK"),
        Knob::new(ParamId::DelayMix, "MIX"),
    ],
};

/// Reverb.
pub const REVERB_FX: EffectPanel = EffectPanel {
    module: REVERB,
    title: "REVERB",
    knobs: [
        Knob::new(ParamId::ReverbSize, "SIZE"),
        Knob::new(ParamId::ReverbDamp, "DAMP"),
        Knob::new(ParamId::ReverbMix, "MIX"),
    ],
};

impl EffectPanel {
    /// Fila de perillas, centrada en el módulo.
    fn row(&self) -> DesignRect {
        let row = knob_row(self.module);
        let (cx, cy) = row.center();
        DesignRect::centered(cx, cy, CELL_W * 3.0, row.h)
    }

    /// Dibuja el módulo y procesa sus perillas.
    pub fn show(&self, ui: &Ui, layout: &Layout, store: &ParamStore) {
        frame::module(
            ui.painter(),
            layout,
            self.module,
            Some(self.title),
            ACCENT_FX,
        );
        show_knobs(ui, layout, store, self.row(), &self.knobs, ACCENT_FX);
    }

    /// Zonas interactivas del módulo.
    pub fn hit_rects(&self) -> Vec<Hit> {
        knob_hits(self.row(), &self.knobs)
    }
}

/// Zonas interactivas del módulo CHORUS.
pub fn chorus_hit_rects() -> Vec<Hit> {
    vec![(ParamId::ChorusMode.spec().name, CHORUS_MODES)]
}

fn show_chorus(ui: &Ui, layout: &Layout, store: &ParamStore) {
    frame::module(ui.painter(), layout, CHORUS, Some("CHORUS"), ACCENT_FX);
    let selector = Segmented {
        id: "chorus_mode",
        rect: CHORUS_MODES,
        options: &CHORUS_NAMES,
        accent: ACCENT_FX,
    };
    let selected = store.snapshot().effects.chorus.index();
    if let Some(index) = selector.show(ui, layout, selected) {
        set_choice(store, ParamId::ChorusMode, index);
    }
}

/// Dibuja los tres módulos de efectos.
pub fn show(ui: &Ui, layout: &Layout, store: &ParamStore) {
    show_chorus(ui, layout, store);
    DELAY_FX.show(ui, layout, store);
    REVERB_FX.show(ui, layout, store);
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::ChorusMode;

    #[test]
    fn chorus_names_follow_the_parameter_order() {
        assert_eq!(CHORUS_NAMES.len(), ChorusMode::ALL.len());
        for (name, mode) in CHORUS_NAMES.iter().zip(ChorusMode::ALL) {
            assert_eq!(*name, mode.label());
        }
    }
}
