//! Módulo OUTPUT de la caja: VOLUME y medidor estéreo tras el limitador.

use super::{DrumStore, Hit, knob_hit, show_knob};
use crate::layout::DesignRect;
use crate::layout::Layout;
use crate::layout::drums::{METER, OUTPUT, VOLUME_CELL};
use crate::theme::ACCENT_AMP;
use crate::widgets::{frame, meter};
use egui::Ui;
use sinte_core::drums::DrumParamId;

/// Ancho de cada barra del medidor (diseño).
const BAR_W: f32 = 9.0;

/// Dibuja el módulo. `levels` son los niveles lineales `(L, R)` del medidor.
pub fn show(ui: &Ui, layout: &Layout, store: &DrumStore, levels: [f32; 2]) {
    frame::module(ui.painter(), layout, OUTPUT, Some("OUTPUT"), ACCENT_AMP);
    show_knob(
        ui,
        layout,
        store,
        DrumParamId::Volume,
        "VOLUME",
        VOLUME_CELL,
        ACCENT_AMP,
    );
    let painter = ui.painter();
    frame::display(painter, layout, METER);
    let bars = DesignRect::new(METER.x + 8.0, METER.y + 8.0, BAR_W, METER.h - 16.0);
    for (level, offset) in levels.into_iter().zip([0.0, BAR_W + 3.0]) {
        let bar = DesignRect::new(bars.x + offset, bars.y, bars.w, bars.h);
        meter::paint_bar(painter, layout, bar, level);
    }
}

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    vec![knob_hit(DrumParamId::Volume, VOLUME_CELL)]
}
