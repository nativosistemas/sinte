//! Marco de un módulo (tarjeta con título y marca de acento) y recuadro de gráfico.

use super::paint::text;
use crate::layout::{DesignRect, Layout, TITLE_H};
use crate::theme::{BORDER, DISPLAY_BG, FONT_TITLE, PANEL, RADIUS_CONTROL, RADIUS_PANEL, TEXT};
use egui::{Align2, Color32, Painter, Stroke, StrokeKind};

/// Dibuja la tarjeta de un módulo. Con `title` añade la barra de título y la marca de acento.
pub fn module(
    painter: &Painter,
    layout: &Layout,
    rect: DesignRect,
    title: Option<&str>,
    accent: Color32,
) {
    let screen = rect.to_screen(layout);
    let radius = layout.len(RADIUS_PANEL);
    painter.rect_filled(screen, radius, PANEL);
    painter.rect_stroke(
        screen,
        radius,
        Stroke::new(layout.len(1.0), BORDER),
        StrokeKind::Inside,
    );
    let Some(title) = title else { return };
    let cy = rect.y + TITLE_H / 2.0 + 1.0;
    let mark = DesignRect::new(rect.x + 12.0, cy - 5.0, 3.0, 10.0);
    painter.rect_filled(mark.to_screen(layout), layout.len(1.5), accent);
    text(
        painter,
        layout,
        (rect.x + 21.0, cy),
        Align2::LEFT_CENTER,
        title,
        FONT_TITLE,
        TEXT,
    );
}

/// Dibuja el recuadro oscuro de un gráfico (curva, vista del LFO, medidor).
pub fn display(painter: &Painter, layout: &Layout, rect: DesignRect) {
    let screen = rect.to_screen(layout);
    let radius = layout.len(RADIUS_CONTROL);
    painter.rect_filled(screen, radius, DISPLAY_BG);
    painter.rect_stroke(
        screen,
        radius,
        Stroke::new(layout.len(1.0), BORDER),
        StrokeKind::Inside,
    );
}
