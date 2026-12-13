//! Módulo OUTPUT: modo de voces (MONO / POLY) con contador, PAN, VOLUME y medidor de
//! nivel de salida (pico estéreo tras el limitador).

use super::{Hit, knob_hits, set_choice, show_knobs};
use crate::layout::{DesignRect, Layout, OUTPUT, knob_row, top_zone};
use crate::theme::{ACCENT_AMP, DISPLAY_GRID, FONT_SMALL, TEXT_DIM};
use crate::widgets::knob::Knob;
use crate::widgets::meter::{self, METER_FLOOR_DB, db_to_fraction};
use crate::widgets::segmented::{self, Segmented};
use crate::widgets::{frame, paint};
use egui::{Align2, Painter, Stroke, Ui};
use sinte_core::constants::MAX_VOICES;
use sinte_core::{ParamId, ParamSource, ParamStore, VoiceMode};

/// Ancho del selector de modo (diseño).
const MODE_W: f32 = 112.0;
/// Alto del selector de modo (diseño).
const MODE_H: f32 = 28.0;
/// Ancho reservado a las perillas (diseño).
const KNOBS_W: f32 = 148.0;
/// Ancho del recuadro del medidor (diseño).
const METER_W: f32 = 70.0;
/// Ancho de cada barra del medidor (diseño).
const BAR_W: f32 = 9.0;
/// Marcas de la escala del medidor, en dB.
const SCALE_DB: [f32; 5] = [0.0, -12.0, -24.0, -36.0, METER_FLOOR_DB];

const ZONE: DesignRect = top_zone(OUTPUT);
const ROW: DesignRect = knob_row(OUTPUT);
/// Selector MONO / POLY (diseño).
pub const MODE: DesignRect =
    DesignRect::new(ZONE.x, ZONE.y + (ZONE.h - MODE_H) / 2.0, MODE_W, MODE_H);
/// Recuadro del medidor (diseño).
pub const METER: DesignRect =
    DesignRect::new(ZONE.right() - METER_W, ROW.y + 2.0, METER_W, ROW.h - 6.0);

/// Modos en el orden del parámetro (0 = MONO, 1 = POLY).
const MODES: [VoiceMode; 2] = [VoiceMode::Mono, VoiceMode::Poly];
const MODE_NAMES: [&str; 2] = ["MONO", "POLY"];

/// Perillas de salida.
pub const KNOBS: [Knob; 2] = [
    Knob::new(ParamId::Pan, "PAN"),
    Knob::new(ParamId::Volume, "VOLUME"),
];

fn knobs_row() -> DesignRect {
    DesignRect::new(ROW.x, ROW.y, KNOBS_W, ROW.h)
}

/// Texto del contador de voces (`"3/8 voices"`).
pub fn voices_text(active: u8) -> String {
    format!("{active}/{MAX_VOICES} voices")
}

/// Índice del parámetro `VoiceMode` para un modo.
pub fn mode_index(mode: VoiceMode) -> u8 {
    match mode {
        VoiceMode::Mono => 0,
        VoiceMode::Poly => 1,
    }
}

/// Dibuja el módulo y procesa sus controles. `levels` son los niveles lineales `(L, R)`
/// que muestra el medidor.
pub fn show(ui: &Ui, layout: &Layout, store: &ParamStore, active_voices: u8, levels: [f32; 2]) {
    frame::module(ui.painter(), layout, OUTPUT, Some("OUTPUT"), ACCENT_AMP);
    let selector = Segmented {
        id: "voice_mode",
        rect: MODE,
        options: &MODE_NAMES,
        accent: ACCENT_AMP,
    };
    let selected = mode_index(store.snapshot().voice_mode);
    if let Some(index) = selector.show(ui, layout, selected) {
        set_choice(store, ParamId::VoiceMode, index);
        let mode = MODES.get(usize::from(index)).map_or("?", |m| m.label());
        tracing::debug!(event = "voice_mode_changed", mode);
    }
    segmented::caption(ui.painter(), layout, MODE, &voices_text(active_voices));
    show_knobs(ui, layout, store, knobs_row(), &KNOBS, ACCENT_AMP);
    paint_meter(ui.painter(), layout, METER, levels);
}

/// Medidor estéreo con escala en dB dentro de `rect` (también lo usa el sampler).
pub fn paint_meter(painter: &Painter, layout: &Layout, rect: DesignRect, levels: [f32; 2]) {
    frame::display(painter, layout, rect);
    let bars = DesignRect::new(rect.x + 8.0, rect.y + 8.0, BAR_W, rect.h - 16.0);
    for (level, offset) in levels.into_iter().zip([0.0, BAR_W + 3.0]) {
        let bar = DesignRect::new(bars.x + offset, bars.y, bars.w, bars.h);
        meter::paint_bar(painter, layout, bar, level);
    }
    let scale_x = bars.x + 2.0 * BAR_W + 8.0;
    for db in SCALE_DB {
        let y = bars.bottom() - bars.h * db_to_fraction(db);
        painter.line_segment(
            [layout.pos(scale_x, y), layout.pos(scale_x + 4.0, y)],
            Stroke::new(layout.len(1.0), DISPLAY_GRID),
        );
        paint::text(
            painter,
            layout,
            (scale_x + 7.0, y),
            Align2::LEFT_CENTER,
            format!("{db:.0}"),
            FONT_SMALL,
            TEXT_DIM,
        );
    }
}

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    let mut hits = vec![(ParamId::VoiceMode.spec().name, MODE)];
    hits.extend(knob_hits(knobs_row(), &KNOBS));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_indices_match_the_store() {
        let store = ParamStore::new();
        for (mode, name) in MODES.into_iter().zip(MODE_NAMES) {
            store
                .set(ParamId::VoiceMode, f32::from(mode_index(mode)))
                .unwrap();
            assert_eq!(store.snapshot().voice_mode, mode);
            assert_eq!(name, mode.label());
        }
        assert_eq!(voices_text(3), "3/8 voices");
    }

    #[test]
    fn knobs_and_meter_do_not_overlap() {
        assert!(knobs_row().right() < METER.x);
        assert!(OUTPUT.contains_rect(&METER));
        // El contador de voces cabe a la derecha del selector.
        assert!(MODE.right() + 10.0 + 70.0 <= ZONE.right());
    }
}
