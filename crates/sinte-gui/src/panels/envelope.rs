//! Módulos de envolvente (AMP ENV y FILTER ENV): gráfico de la curva ADSR y perillas
//! ATTACK · DECAY · SUSTAIN · RELEASE. Un solo componente para las dos envolventes.

use super::{Hit, knob_hits, show_knobs};
use crate::layout::{AMP_ENV, DesignRect, FILTER_ENV, Layout, knob_row, top_zone};
use crate::theme::{ACCENT_AMP, ACCENT_FILTER, DISPLAY_GRID, FONT_SMALL, TEXT_DIM};
use crate::widgets::knob::Knob;
use crate::widgets::{frame, paint};
use egui::{Align2, Color32, Painter, Stroke, Ui};
use sinte_core::{ParamId, ParamStore};

/// Fracción del ancho del gráfico reservada a cada etapa (A, D, S, R).
const SEGMENT_SHARE: f32 = 0.25;
/// Ancho mínimo de una etapa del gráfico, como fracción de su parte.
const MIN_SEGMENT: f32 = 0.08;
/// Margen interior del gráfico (diseño).
const CURVE_INSET: f32 = 5.0;
/// Letras de las etapas, bajo cada tramo de la curva.
const STAGE_LABELS: [&str; 4] = ["A", "D", "S", "R"];

/// Un módulo de envolvente.
#[derive(Debug, Clone, Copy)]
pub struct EnvelopePanel {
    /// Rectángulo del módulo.
    pub module: DesignRect,
    /// Título.
    pub title: &'static str,
    /// Color de acento.
    pub accent: Color32,
    /// Perillas A · D · S · R.
    pub knobs: [Knob; 4],
}

/// Envolvente de amplitud.
pub const AMP: EnvelopePanel = EnvelopePanel {
    module: AMP_ENV,
    title: "AMP ENV",
    accent: ACCENT_AMP,
    knobs: [
        Knob::new(ParamId::Attack, "ATTACK"),
        Knob::new(ParamId::Decay, "DECAY"),
        Knob::new(ParamId::Sustain, "SUSTAIN"),
        Knob::new(ParamId::Release, "RELEASE"),
    ],
};

/// Envolvente del filtro.
pub const FILTER: EnvelopePanel = EnvelopePanel {
    module: FILTER_ENV,
    title: "FILTER ENV",
    accent: ACCENT_FILTER,
    knobs: [
        Knob::new(ParamId::FilterAttack, "ATTACK"),
        Knob::new(ParamId::FilterDecay, "DECAY"),
        Knob::new(ParamId::FilterSustain, "SUSTAIN"),
        Knob::new(ParamId::FilterRelease, "RELEASE"),
    ],
};

/// Puntos de la curva ADSR (diseño) dentro de `rect`.
///
/// `attack`, `decay` y `release` son posiciones normalizadas de sus perillas (0..1, ya en
/// escala logarítmica, como se ven); `sustain` es el nivel 0..1. Cada etapa ocupa como
/// máximo un cuarto del ancho; el tramo de sustain tiene ancho fijo.
pub fn curve_points(
    rect: DesignRect,
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
) -> [(f32, f32); 5] {
    let part = rect.w * SEGMENT_SHARE;
    let width = |t: f32| part * (MIN_SEGMENT + (1.0 - MIN_SEGMENT) * t.clamp(0.0, 1.0));
    let bottom = rect.bottom();
    let sustain_y = bottom - rect.h * sustain.clamp(0.0, 1.0);
    let x1 = rect.x + width(attack);
    let x2 = x1 + width(decay);
    let x3 = x2 + part;
    let x4 = x3 + width(release);
    [
        (rect.x, bottom),
        (x1, rect.y),
        (x2, sustain_y),
        (x3, sustain_y),
        (x4, bottom),
    ]
}

impl EnvelopePanel {
    /// Recuadro del gráfico (diseño).
    pub const fn curve(&self) -> DesignRect {
        top_zone(self.module)
    }

    /// Dibuja el módulo y procesa sus perillas.
    pub fn show(&self, ui: &Ui, layout: &Layout, store: &ParamStore) {
        frame::module(
            ui.painter(),
            layout,
            self.module,
            Some(self.title),
            self.accent,
        );
        self.paint_curve(ui.painter(), layout, store);
        let row = knob_row(self.module);
        show_knobs(ui, layout, store, row, &self.knobs, self.accent);
    }

    fn paint_curve(&self, painter: &Painter, layout: &Layout, store: &ParamStore) {
        let rect = self.curve();
        frame::display(painter, layout, rect);
        let inner = rect.inset(CURVE_INSET);
        for level in [0.25, 0.5, 0.75] {
            let y = inner.y + inner.h * (1.0 - level);
            painter.line_segment(
                [layout.pos(inner.x, y), layout.pos(inner.right(), y)],
                Stroke::new(layout.len(1.0), DISPLAY_GRID),
            );
        }
        let [attack, decay, sustain, release] = self.knobs.map(|k| k.param);
        let normalized = |id: ParamId| id.spec().normalize(store.get(id));
        let points = curve_points(
            inner,
            normalized(attack),
            normalized(decay),
            store.get(sustain),
            normalized(release),
        );
        paint::filled_curve(painter, layout, &points, inner.bottom(), self.accent);
        for (pair, label) in points.windows(2).zip(STAGE_LABELS) {
            if let [(x0, _), (x1, _)] = *pair {
                paint::text(
                    painter,
                    layout,
                    (f32::midpoint(x0, x1), inner.bottom() - 1.0),
                    Align2::CENTER_BOTTOM,
                    label,
                    FONT_SMALL,
                    TEXT_DIM,
                );
            }
        }
    }

    /// Zonas interactivas del módulo.
    pub fn hit_rects(&self) -> Vec<Hit> {
        knob_hits(knob_row(self.module), &self.knobs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECT: DesignRect = DesignRect::new(0.0, 0.0, 400.0, 100.0);

    #[test]
    fn curve_has_adsr_shape() {
        let p = curve_points(RECT, 0.5, 0.5, 0.6, 0.5);
        assert_eq!(p[0], (0.0, 100.0), "empieza abajo a la izquierda");
        assert!((p[1].1 - 0.0).abs() < 1e-6, "el ataque llega arriba");
        assert!((p[2].1 - 40.0).abs() < 1e-4, "el decay baja al sustain");
        assert!((p[3].1 - p[2].1).abs() < 1e-6, "sustain plano");
        assert!((p[4].1 - 100.0).abs() < 1e-6, "el release vuelve a 0");
        for w in p.windows(2) {
            assert!(w[1].0 > w[0].0, "x crece");
        }
    }

    #[test]
    fn curve_stays_inside_rect() {
        for t in [0.0, 1.0] {
            for s in [0.0, 1.0] {
                for (x, y) in curve_points(RECT, t, t, s, t) {
                    assert!((0.0..=400.0).contains(&x) && (0.0..=100.0).contains(&y));
                }
            }
        }
    }

    #[test]
    fn longer_times_draw_wider_segments() {
        let short = curve_points(RECT, 0.0, 0.0, 0.5, 0.0);
        let long = curve_points(RECT, 1.0, 1.0, 0.5, 1.0);
        assert!(long[1].0 > short[1].0);
        assert!(long[4].0 - long[3].0 > short[4].0 - short[3].0);
    }

    #[test]
    fn both_envelopes_control_their_own_parameters() {
        let amp = AMP.knobs.map(|k| k.param);
        let filter = FILTER.knobs.map(|k| k.param);
        assert_eq!(
            amp,
            [
                ParamId::Attack,
                ParamId::Decay,
                ParamId::Sustain,
                ParamId::Release
            ]
        );
        assert!(filter.iter().all(|id| !amp.contains(id)));
    }
}
