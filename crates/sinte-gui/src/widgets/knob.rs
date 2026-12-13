//! Perilla estándar: arco de valor de 270°, puntero, etiqueta y lectura numérica siempre
//! visible (spec 007, FR-603). Los parámetros bipolares dibujan el arco desde el centro.

use super::drive_param;
use super::paint::{arc_points, polar, text};
use crate::format::format_value;
use crate::layout::{DesignRect, Layout};
use crate::theme::{FONT_LABEL, FONT_VALUE, KNOB_BODY, KNOB_RIM, TEXT, TEXT_DIM, TRACK};
use egui::epaint::PathShape;
use egui::{Align2, Color32, Painter, Pos2, Response, Sense, Stroke, Ui, WidgetInfo};
use sinte_core::{ParamId, ParamSpecOf, ParamStoreOf, ParamTable};
use std::f32::consts::PI;

/// Ángulo del mínimo (abajo a la izquierda).
const START_ANGLE: f32 = 1.25 * PI;
/// Recorrido total en sentido horario.
const SWEEP: f32 = -1.5 * PI;
/// Radio del arco de valor (diseño).
pub const ARC_RADIUS: f32 = 19.0;
/// Radio del cuerpo de la perilla (diseño).
const BODY_RADIUS: f32 = 13.5;
/// Lado de la zona interactiva (diseño).
pub const HIT_SIZE: f32 = 44.0;
/// Distancia del borde superior de la celda al centro de la perilla (diseño).
const CENTER_DY: f32 = 24.0;
/// Distancia del borde superior de la celda al centro de la etiqueta (diseño).
const LABEL_DY: f32 = 55.0;
/// Distancia del borde superior de la celda al centro del valor (diseño).
const VALUE_DY: f32 = 69.0;
/// Diferencia normalizada mínima para dibujar el arco de valor.
const MIN_ARC: f32 = 0.004;

/// Perilla ligada a un parámetro.
#[derive(Debug, Clone, Copy)]
pub struct Knob<P: ParamTable = ParamId> {
    /// Parámetro controlado.
    pub param: P,
    /// Etiqueta bajo la perilla.
    pub label: &'static str,
}

/// Ángulo correspondiente a un valor normalizado.
pub fn angle_for(normalized: f32) -> f32 {
    START_ANGLE + SWEEP * normalized.clamp(0.0, 1.0)
}

/// Origen normalizado del arco de valor: el cero para parámetros bipolares (PAN, FINE,
/// ENV AMT…), el mínimo para el resto.
pub fn arc_origin<P>(spec: &ParamSpecOf<P>) -> f32 {
    if spec.min < 0.0 && spec.max > 0.0 {
        spec.normalize(0.0)
    } else {
        0.0
    }
}

/// Centro de la perilla (diseño) dentro de su celda.
pub fn center_in(cell: DesignRect) -> (f32, f32) {
    (cell.x + cell.w / 2.0, cell.y + CENTER_DY)
}

/// Zona interactiva (diseño) de la perilla de una celda.
pub fn hit_rect(cell: DesignRect) -> DesignRect {
    let (cx, cy) = center_in(cell);
    DesignRect::centered(cx, cy, HIT_SIZE, HIT_SIZE)
}

impl<P: ParamTable> Knob<P> {
    /// Perilla de `param` con su etiqueta.
    pub const fn new(param: P, label: &'static str) -> Self {
        Self { param, label }
    }

    /// Dibuja la perilla en `cell` y procesa la interacción.
    pub fn show(
        &self,
        ui: &Ui,
        layout: &Layout,
        store: &ParamStoreOf<P>,
        cell: DesignRect,
        accent: Color32,
    ) -> Response {
        self.show_with_text(ui, layout, store, cell, accent, None)
    }

    /// Como [`Knob::show`], pero con un texto de valor propio (p. ej. el crossfade efectivo
    /// del sampler); `None` usa el formato del parámetro.
    pub fn show_with_text(
        &self,
        ui: &Ui,
        layout: &Layout,
        store: &ParamStoreOf<P>,
        cell: DesignRect,
        accent: Color32,
        value_text: Option<String>,
    ) -> Response {
        let spec = self.param.spec();
        let id = ui.scope_id().with(("knob", self.param.key()));
        let response = ui.interact(
            hit_rect(cell).to_screen(layout),
            id,
            Sense::click_and_drag(),
        );
        drive_param(ui, &response, store, self.param);

        let value = store.get(self.param);
        let active = response.hovered() || response.dragged();
        let (cx, cy) = center_in(cell);
        paint_dial(
            ui.painter(),
            layout,
            layout.pos(cx, cy),
            spec,
            value,
            accent,
            active,
        );
        let painter = ui.painter();
        text(
            painter,
            layout,
            (cx, cell.y + LABEL_DY),
            Align2::CENTER_CENTER,
            self.label,
            FONT_LABEL,
            TEXT_DIM,
        );
        text(
            painter,
            layout,
            (cx, cell.y + VALUE_DY),
            Align2::CENTER_CENTER,
            value_text.unwrap_or_else(|| format_value(spec, value)),
            FONT_VALUE,
            if active { accent } else { TEXT },
        );
        let label = self.label;
        response.widget_info(|| WidgetInfo::slider(true, f64::from(value), label));
        response
    }
}

fn paint_dial<P>(
    painter: &Painter,
    layout: &Layout,
    center: Pos2,
    spec: &ParamSpecOf<P>,
    value: f32,
    accent: Color32,
    active: bool,
) {
    let normalized = spec.normalize(value);
    let arc = layout.len(ARC_RADIUS);
    let stroke_width = layout.len(3.0);
    painter.add(PathShape::line(
        arc_points(center, arc, START_ANGLE, START_ANGLE + SWEEP),
        Stroke::new(stroke_width, TRACK),
    ));
    let origin = arc_origin(spec);
    if (normalized - origin).abs() > MIN_ARC {
        painter.add(PathShape::line(
            arc_points(center, arc, angle_for(origin), angle_for(normalized)),
            Stroke::new(stroke_width, accent),
        ));
    }
    let body = layout.len(BODY_RADIUS);
    let rim = if active { TEXT } else { KNOB_RIM };
    painter.circle_filled(center, body, KNOB_BODY);
    painter.circle_stroke(center, body, Stroke::new(layout.len(1.2), rim));
    let angle = angle_for(normalized);
    painter.line_segment(
        [
            polar(center, body * 0.35, angle),
            polar(center, body * 0.88, angle),
        ],
        Stroke::new(layout.len(2.0), TEXT),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::MIN_HIT_SIZE;

    #[test]
    fn angles_cover_270_degrees_clockwise() {
        assert!((angle_for(0.0) - 1.25 * PI).abs() < 1e-6);
        assert!((angle_for(0.5) - 0.5 * PI).abs() < 1e-6, "centro arriba");
        assert!((angle_for(1.0) + 0.25 * PI).abs() < 1e-6);
        assert!((angle_for(2.0) - angle_for(1.0)).abs() < 1e-6);
    }

    #[test]
    fn bipolar_params_draw_from_zero_and_unipolar_from_min() {
        assert!((arc_origin(ParamId::Pan.spec()) - 0.5).abs() < 1e-6);
        assert!((arc_origin(ParamId::Fine.spec()) - 0.5).abs() < 1e-6);
        assert!((arc_origin(ParamId::FilterEnvAmount.spec()) - 0.5).abs() < 1e-6);
        assert!(arc_origin(ParamId::Cutoff.spec()).abs() < 1e-6);
        assert!(arc_origin(ParamId::Volume.spec()).abs() < 1e-6);
    }

    #[test]
    fn hit_area_is_centred_on_the_dial_and_large_enough() {
        let cell = DesignRect::new(100.0, 200.0, 60.0, 80.0);
        let hit = hit_rect(cell);
        assert_eq!(hit.center(), center_in(cell));
        assert!(hit.w >= MIN_HIT_SIZE && hit.h >= MIN_HIT_SIZE);
        assert!(cell.contains_rect(&hit));
        const { assert!(VALUE_DY + 6.0 <= crate::layout::KNOB_ROW_H) };
        const { assert!(CENTER_DY - ARC_RADIUS >= 2.0) };
    }
}
