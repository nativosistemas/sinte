//! Primitivas de pintado en coordenadas de diseño: texto, arcos y curvas rellenas.

use crate::layout::Layout;
use egui::epaint::PathShape;
use egui::{Align2, Color32, FontId, Painter, Pos2, Shape, Stroke, vec2};

/// Segmentos por radián de los arcos (suaves a cualquier escala razonable).
const ARC_SEGMENTS_PER_RADIAN: f32 = 6.0;
/// Opacidad del relleno bajo una curva.
const CURVE_FILL_OPACITY: f32 = 0.16;

/// Punto de un ángulo (radianes, matemático: 0 = derecha, positivo = antihorario) en pantalla.
pub fn polar(center: Pos2, radius: f32, angle: f32) -> Pos2 {
    center + vec2(angle.cos(), -angle.sin()) * radius
}

/// Puntos de un arco de `from` a `to` (radianes; cualquier sentido), extremos incluidos.
pub fn arc_points(center: Pos2, radius: f32, from: f32, to: f32) -> Vec<Pos2> {
    let steps = ((to - from).abs() * ARC_SEGMENTS_PER_RADIAN)
        .ceil()
        .max(1.0);
    let mut points = Vec::new();
    let mut step = 0.0;
    while step <= steps {
        points.push(polar(center, radius, from + (to - from) * step / steps));
        step += 1.0;
    }
    points
}

/// Texto de una línea anclado en el punto de diseño `pos`.
pub fn text(
    painter: &Painter,
    layout: &Layout,
    pos: (f32, f32),
    align: Align2,
    content: impl ToString,
    size: f32,
    color: Color32,
) {
    painter.text(
        layout.pos(pos.0, pos.1),
        align,
        content,
        FontId::proportional(layout.len(size)),
        color,
    );
}

/// Línea quebrada por puntos de diseño.
pub fn polyline(painter: &Painter, layout: &Layout, points: &[(f32, f32)], color: Color32) {
    let screen: Vec<Pos2> = points.iter().map(|&(x, y)| layout.pos(x, y)).collect();
    painter.add(PathShape::line(screen, Stroke::new(layout.len(1.8), color)));
}

/// Curva (puntos de diseño con `x` creciente) con relleno translúcido hasta `bottom`.
pub fn filled_curve(
    painter: &Painter,
    layout: &Layout,
    points: &[(f32, f32)],
    bottom: f32,
    color: Color32,
) {
    let fill = color.gamma_multiply(CURVE_FILL_OPACITY);
    // Un trapecio (convexo) por tramo: el relleno es correcto con cualquier forma de curva.
    for pair in points.windows(2) {
        if let [(x0, y0), (x1, y1)] = *pair {
            let quad = vec![
                layout.pos(x0, y0),
                layout.pos(x1, y1),
                layout.pos(x1, bottom),
                layout.pos(x0, bottom),
            ];
            painter.add(Shape::convex_polygon(quad, fill, Stroke::NONE));
        }
    }
    polyline(painter, layout, points, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;
    use std::f32::consts::PI;

    #[test]
    fn polar_uses_math_angles_with_screen_y_down() {
        let c = pos2(10.0, 10.0);
        assert!((polar(c, 5.0, 0.0) - pos2(15.0, 10.0)).length() < 1e-5);
        assert!(
            (polar(c, 5.0, PI / 2.0) - pos2(10.0, 5.0)).length() < 1e-5,
            "arriba"
        );
    }

    #[test]
    fn arc_includes_both_ends_and_stays_on_the_circle() {
        let c = pos2(0.0, 0.0);
        let points = arc_points(c, 2.0, 1.25 * PI, -0.25 * PI);
        assert!(points.len() > 8);
        assert!((points[0] - polar(c, 2.0, 1.25 * PI)).length() < 1e-4);
        assert!((*points.last().unwrap() - polar(c, 2.0, -0.25 * PI)).length() < 1e-4);
        assert!(
            points
                .iter()
                .all(|p| (p.to_vec2().length() - 2.0).abs() < 1e-4)
        );
        assert_eq!(
            arc_points(c, 2.0, 1.0, 1.0).len(),
            2,
            "arco vacío: sin panic"
        );
    }
}
