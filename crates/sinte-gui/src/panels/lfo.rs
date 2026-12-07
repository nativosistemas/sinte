//! Módulo LFO (spec 004): selector de forma, vista de la forma y perillas
//! RATE · VIBRATO · TREMOLO · FILTER · PWM.

use super::{Hit, knob_hits, set_choice, show_knobs};
use crate::format::format_value;
use crate::layout::{DesignRect, LFO, Layout, knob_row, top_zone};
use crate::theme::{ACCENT_LFO, DISPLAY_GRID, FONT_SMALL, TEXT_DIM};
use crate::widgets::knob::Knob;
use crate::widgets::segmented::Segmented;
use crate::widgets::{frame, paint};
use egui::{Align2, Painter, Stroke, Ui};
use sinte_core::lfo::wave_value;
use sinte_core::{LfoWave, ParamId, ParamSource, ParamStore};

/// Ciclos dibujados en la vista.
const PREVIEW_CYCLES: f32 = 3.0;
/// Puntos de la vista.
const PREVIEW_POINTS: u16 = 240;
/// Valores ilustrativos de S&H, uno por ciclo de la vista (no es el ruido real).
const PREVIEW_HELD: [f32; 3] = [0.6, -0.7, 0.2];
/// Ancho del selector de forma (diseño).
const WAVE_W: f32 = 200.0;
/// Alto del selector de forma (diseño).
const WAVE_H: f32 = 28.0;

const ZONE: DesignRect = top_zone(LFO);
/// Selector de forma (diseño).
pub const WAVE: DesignRect =
    DesignRect::new(ZONE.x, ZONE.y + (ZONE.h - WAVE_H) / 2.0, WAVE_W, WAVE_H);
/// Recuadro de la vista de la forma (diseño).
pub const PREVIEW: DesignRect =
    DesignRect::new(ZONE.x + WAVE_W + 8.0, ZONE.y, ZONE.w - WAVE_W - 8.0, ZONE.h);

const WAVE_NAMES: [&str; 5] = ["SIN", "TRI", "SQR", "SAW", "S&H"];

/// Perillas del LFO.
pub const KNOBS: [Knob; 5] = [
    Knob::new(ParamId::LfoRate, "RATE"),
    Knob::new(ParamId::LfoPitch, "VIBRATO"),
    Knob::new(ParamId::LfoAmp, "TREMOLO"),
    Knob::new(ParamId::LfoFilter, "FILTER"),
    Knob::new(ParamId::LfoPwm, "PWM"),
];

/// Puntos (diseño) de `PREVIEW_CYCLES` ciclos de la forma `wave` dentro de `rect`.
pub fn preview_points(rect: DesignRect, wave: LfoWave) -> Vec<(f32, f32)> {
    (0..PREVIEW_POINTS)
        .map(|i| {
            let x = f32::from(i) / f32::from(PREVIEW_POINTS - 1);
            let cycles = x * PREVIEW_CYCLES;
            let cycle = usize::from(i) * PREVIEW_HELD.len() / usize::from(PREVIEW_POINTS);
            let held = PREVIEW_HELD.get(cycle).copied().unwrap_or(0.0);
            let value = wave_value(wave, cycles.fract(), held);
            (rect.x + rect.w * x, rect.y + rect.h * (1.0 - value) / 2.0)
        })
        .collect()
}

/// Dibuja el módulo y procesa sus controles.
pub fn show(ui: &Ui, layout: &Layout, store: &ParamStore) {
    frame::module(ui.painter(), layout, LFO, Some("LFO"), ACCENT_LFO);
    let wave = store.snapshot().lfo.wave;
    let selector = Segmented {
        id: "lfo_wave",
        rect: WAVE,
        options: &WAVE_NAMES,
        accent: ACCENT_LFO,
    };
    if let Some(index) = selector.show(ui, layout, wave.index()) {
        set_choice(store, ParamId::LfoWave, index);
    }
    paint_preview(ui.painter(), layout, store, wave);
    show_knobs(ui, layout, store, knob_row(LFO), &KNOBS, ACCENT_LFO);
}

fn paint_preview(painter: &Painter, layout: &Layout, store: &ParamStore, wave: LfoWave) {
    frame::display(painter, layout, PREVIEW);
    let (_, mid) = PREVIEW.center();
    painter.line_segment(
        [
            layout.pos(PREVIEW.x + 2.0, mid),
            layout.pos(PREVIEW.right() - 2.0, mid),
        ],
        Stroke::new(layout.len(1.0), DISPLAY_GRID),
    );
    // Margen interior para que la línea no toque el borde.
    let inner = DesignRect::new(
        PREVIEW.x + 6.0,
        PREVIEW.y + 12.0,
        PREVIEW.w - 12.0,
        PREVIEW.h - 20.0,
    );
    paint::polyline(painter, layout, &preview_points(inner, wave), ACCENT_LFO);
    paint::text(
        painter,
        layout,
        (PREVIEW.right() - 5.0, PREVIEW.y + 3.0),
        Align2::RIGHT_TOP,
        format_value(ParamId::LfoRate.spec(), store.get(ParamId::LfoRate)),
        FONT_SMALL,
        TEXT_DIM,
    );
}

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    let mut hits = vec![(ParamId::LfoWave.spec().name, WAVE)];
    hits.extend(knob_hits(knob_row(LFO), &KNOBS));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_stays_inside_and_spans_the_width() {
        for wave in LfoWave::ALL {
            let p = preview_points(PREVIEW, wave);
            assert!((p[0].0 - PREVIEW.x).abs() < 1e-3);
            assert!((p.last().unwrap().0 - PREVIEW.right()).abs() < 1e-3);
            for (x, y) in p {
                assert!((PREVIEW.x..=PREVIEW.right()).contains(&x));
                assert!((PREVIEW.y..=PREVIEW.bottom()).contains(&y), "{wave:?}");
            }
        }
    }

    #[test]
    fn sample_and_hold_preview_is_stepped() {
        let p = preview_points(PREVIEW, LfoWave::SampleHold);
        // Un escalón por ciclo: dos cambios de nivel entre tres valores retenidos.
        let steps = p
            .windows(2)
            .filter(|w| (w[1].1 - w[0].1).abs() > 1e-3)
            .count();
        assert_eq!(steps, PREVIEW_HELD.len() - 1);
    }

    #[test]
    fn wave_names_follow_the_parameter_order() {
        for (name, wave) in WAVE_NAMES.iter().zip(LfoWave::ALL) {
            assert_eq!(*name, wave.label());
        }
        assert!(ZONE.contains_rect(&WAVE) && ZONE.contains_rect(&PREVIEW));
        const { assert!(WAVE.right() < PREVIEW.x) };
    }
}
