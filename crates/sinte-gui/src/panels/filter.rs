//! Módulo FILTER (spec 002): selector LP · BP · HP, curva de respuesta y perillas
//! CUTOFF · RESO · ENV AMT · KEY TRK.

use super::{Hit, knob_hits, set_choice, show_knobs};
use crate::layout::{DesignRect, FILTER, Layout, knob_row, top_zone};
use crate::theme::{ACCENT_FILTER, DISPLAY_GRID};
use crate::widgets::knob::Knob;
use crate::widgets::segmented::Segmented;
use crate::widgets::{frame, paint};
use egui::{Painter, Stroke, Ui};
use sinte_core::filter::{resonance_to_q, response_magnitude};
use sinte_core::{FilterType, ParamId, ParamSource, ParamStore};

/// Frecuencia mínima del eje de la curva de respuesta, en Hz.
const PLOT_MIN_HZ: f32 = 20.0;
/// Frecuencia máxima del eje de la curva, en Hz.
const PLOT_MAX_HZ: f32 = 20_000.0;
/// Mínimo vertical de la curva, en dB.
const PLOT_MIN_DB: f32 = -30.0;
/// Máximo vertical de la curva, en dB (deja ver el pico de resonancia, ≈ +21,6 dB).
const PLOT_MAX_DB: f32 = 24.0;
/// Puntos de la curva de respuesta.
const PLOT_POINTS: u16 = 64;
/// Ancho del selector de modo (diseño).
const TYPE_W: f32 = 102.0;
/// Alto del selector de modo (diseño).
const TYPE_H: f32 = 28.0;

const ZONE: DesignRect = top_zone(FILTER);
/// Selector de modo (diseño).
pub const TYPE: DesignRect =
    DesignRect::new(ZONE.x, ZONE.y + (ZONE.h - TYPE_H) / 2.0, TYPE_W, TYPE_H);
/// Recuadro de la curva de respuesta (diseño).
pub const PLOT: DesignRect =
    DesignRect::new(ZONE.x + TYPE_W + 8.0, ZONE.y, ZONE.w - TYPE_W - 8.0, ZONE.h);

/// Nombres de los modos del filtro, en orden de índice (también los usa el sampler).
pub const TYPE_NAMES: [&str; 3] = ["LP", "BP", "HP"];

/// Perillas del filtro.
pub const KNOBS: [Knob; 4] = [
    Knob::new(ParamId::Cutoff, "CUTOFF"),
    Knob::new(ParamId::Resonance, "RESO"),
    Knob::new(ParamId::FilterEnvAmount, "ENV AMT"),
    Knob::new(ParamId::KeyTrack, "KEY TRK"),
];

/// Puntos (diseño) de la curva de respuesta del modo `filter_type` dentro de `rect`, con
/// eje X logarítmico de 20 Hz a 20 kHz y eje Y en dB de `PLOT_MIN_DB` a `PLOT_MAX_DB`.
pub fn response_points(
    rect: DesignRect,
    filter_type: FilterType,
    cutoff_hz: f32,
    q: f32,
) -> Vec<(f32, f32)> {
    let span = (PLOT_MAX_HZ / PLOT_MIN_HZ).ln();
    (0..PLOT_POINTS)
        .map(|i| {
            let t = f32::from(i) / f32::from(PLOT_POINTS - 1);
            let freq = PLOT_MIN_HZ * (span * t).exp();
            let gain = response_magnitude(filter_type, cutoff_hz, q, freq);
            (rect.x + rect.w * t, db_to_y(rect, 20.0 * gain.log10()))
        })
        .collect()
}

/// Coordenada Y (diseño) de un nivel en dB, saturada al recuadro.
fn db_to_y(rect: DesignRect, db: f32) -> f32 {
    let db = if db.is_finite() { db } else { PLOT_MIN_DB };
    let t = ((db - PLOT_MIN_DB) / (PLOT_MAX_DB - PLOT_MIN_DB)).clamp(0.0, 1.0);
    rect.y + rect.h * (1.0 - t)
}

/// Dibuja el módulo y procesa sus controles.
pub fn show(ui: &Ui, layout: &Layout, store: &ParamStore) {
    frame::module(ui.painter(), layout, FILTER, Some("FILTER"), ACCENT_FILTER);
    let filter_type = store.snapshot().filter.filter_type;
    let selector = Segmented {
        id: "filter_type",
        rect: TYPE,
        options: &TYPE_NAMES,
        accent: ACCENT_FILTER,
    };
    if let Some(index) = selector.show(ui, layout, filter_type.index()) {
        set_choice(store, ParamId::FilterType, index);
    }
    paint_response(ui.painter(), layout, store, filter_type);
    show_knobs(ui, layout, store, knob_row(FILTER), &KNOBS, ACCENT_FILTER);
}

fn paint_response(painter: &Painter, layout: &Layout, store: &ParamStore, kind: FilterType) {
    frame::display(painter, layout, PLOT);
    let inner = PLOT.inset(2.0);
    let zero_db = db_to_y(inner, 0.0);
    painter.line_segment(
        [
            layout.pos(inner.x, zero_db),
            layout.pos(inner.right(), zero_db),
        ],
        Stroke::new(layout.len(1.0), DISPLAY_GRID),
    );
    let points = response_points(
        inner,
        kind,
        store.get(ParamId::Cutoff),
        resonance_to_q(store.get(ParamId::Resonance)),
    );
    paint::filled_curve(painter, layout, &points, inner.bottom(), ACCENT_FILTER);
}

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    let mut hits = vec![(ParamId::FilterType.spec().name, TYPE)];
    hits.extend(knob_hits(knob_row(FILTER), &KNOBS));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::constants::{MAX_FILTER_Q, MIN_FILTER_Q};

    #[test]
    fn low_pass_curve_is_flat_then_falls() {
        let p = response_points(PLOT, FilterType::LowPass, 1_000.0, MIN_FILTER_Q);
        let flat = db_to_y(PLOT, 0.0);
        assert!((p[0].1 - flat).abs() < 0.5, "graves a 0 dB");
        assert!(
            p.last().unwrap().1 > p[0].1 + PLOT.h * 0.3,
            "agudos atenuados"
        );
    }

    #[test]
    fn high_pass_curve_is_the_mirror() {
        let p = response_points(PLOT, FilterType::HighPass, 1_000.0, MIN_FILTER_Q);
        assert!(p[0].1 > p.last().unwrap().1);
    }

    #[test]
    fn resonance_shows_a_peak_and_stays_inside() {
        let p = response_points(PLOT, FilterType::LowPass, 1_000.0, MAX_FILTER_Q);
        let top = p.iter().map(|q| q.1).fold(f32::MAX, f32::min);
        assert!(top < db_to_y(PLOT, 15.0), "pico visible");
        for (x, y) in p {
            assert!((PLOT.x..=PLOT.right()).contains(&x));
            assert!((PLOT.y..=PLOT.bottom()).contains(&y));
        }
    }

    #[test]
    fn type_names_follow_the_parameter_order() {
        for (name, filter_type) in TYPE_NAMES.iter().zip(FilterType::ALL) {
            assert_eq!(*name, filter_type.label());
        }
        assert!(ZONE.contains_rect(&TYPE) && ZONE.contains_rect(&PLOT));
        const { assert!(TYPE.right() < PLOT.x) };
    }
}
