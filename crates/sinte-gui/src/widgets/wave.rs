//! Vista de la forma de onda del sampler (`WaveView`, spec 014, justificada en el plan).
//!
//! Solo muestra: no tiene zona interactiva (no entra en `hit_rects()`). Dibuja los pares
//! mínimo/máximo del resumen del sample, las marcas START y END y, en modo LOOP, LOOP START,
//! LOOP END y el tramo de loop sombreado. Las marcas se mueven con sus perillas (FR-1451).

use crate::layout::{DesignRect, Layout};
use crate::theme::{RADIUS_CONTROL, TEXT_DIM, WAVE_BG, WAVE_LOOP_ALPHA, WAVE_MARK_W};
use egui::{Color32, Painter, Stroke};

/// Posiciones de las marcas, como fracciones `0..=1` del sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveMarks {
    /// START.
    pub start: f32,
    /// END.
    pub end: f32,
    /// LOOP START.
    pub loop_start: f32,
    /// LOOP END.
    pub loop_end: f32,
    /// Modo LOOP (sombrea el tramo de loop).
    pub looping: bool,
}

/// X de diseño de la fracción `f` dentro de `rect`.
fn x_at(rect: DesignRect, f: f32) -> f32 {
    rect.x + rect.w * f.clamp(0.0, 1.0)
}

/// Dibuja la vista. `points` son pares (mínimo, máximo) en `[-1, 1]`; vacío = sin sample.
pub fn show(
    painter: &Painter,
    layout: &Layout,
    rect: DesignRect,
    points: &[(f32, f32)],
    marks: Option<WaveMarks>,
    accent: Color32,
) {
    painter.rect_filled(rect.to_screen(layout), layout.len(RADIUS_CONTROL), WAVE_BG);
    let inner = rect.inset(4.0);
    if let Some(m) = marks.filter(|m| m.looping) {
        let (a, b) = (x_at(inner, m.loop_start), x_at(inner, m.loop_end));
        let zone = DesignRect::new(a, inner.y, (b - a).max(0.0), inner.h);
        let fill =
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), WAVE_LOOP_ALPHA);
        painter.rect_filled(zone.to_screen(layout), 0.0, fill);
    }
    let count = u16::try_from(points.len()).unwrap_or(u16::MAX);
    if count > 0 {
        let (_, cy) = inner.center();
        let half = inner.h / 2.0;
        let step = inner.w / f32::from(count);
        let stroke = Stroke::new(layout.len(1.0), TEXT_DIM);
        for (i, (low, high)) in (0..count).zip(points) {
            let x = inner.x + (f32::from(i) + 0.5) * step;
            let top = cy - high.clamp(-1.0, 1.0) * half;
            // Al menos un trazo visible, aunque el tramo sea silencio.
            let bottom = (cy - low.clamp(-1.0, 1.0) * half).max(top + 0.5);
            painter.line_segment([layout.pos(x, top), layout.pos(x, bottom)], stroke);
        }
    }
    if let Some(m) = marks {
        let stroke = Stroke::new(layout.len(WAVE_MARK_W), accent);
        // Las marcas del loop solo cuentan en LOOP.
        let loop_marks = if m.looping {
            [Some(m.loop_start), Some(m.loop_end)]
        } else {
            [None, None]
        };
        for f in [Some(m.start), Some(m.end)]
            .into_iter()
            .chain(loop_marks)
            .flatten()
        {
            let x = x_at(inner, f);
            painter.line_segment(
                [layout.pos(x, inner.y), layout.pos(x, inner.bottom())],
                stroke,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_placed_proportionally_and_clamped() {
        let rect = DesignRect::new(10.0, 0.0, 100.0, 50.0);
        assert!((x_at(rect, 0.0) - 10.0).abs() < 1e-6);
        assert!((x_at(rect, 0.5) - 60.0).abs() < 1e-6);
        assert!((x_at(rect, 2.0) - 110.0).abs() < 1e-6);
    }
}
