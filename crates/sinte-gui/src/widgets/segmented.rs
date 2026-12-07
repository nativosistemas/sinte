//! Control segmentado: una opción activa entre varias (modo del filtro, forma de onda,
//! MONO / POLY). Un solo widget para todas las elecciones del panel (spec 007, FR-603).

use super::paint::text;
use crate::layout::{DesignRect, Layout};
use crate::theme::{
    CONTROL, CONTROL_HOVER, FONT_VALUE, RADIUS_CONTROL, TEXT, TEXT_DIM, TEXT_ON_ACCENT,
};
use egui::{Align2, Color32, Painter, Rect, Role, Sense, Ui, WidgetInfo};

/// Separación entre segmentos (diseño).
const SEGMENT_GAP: f32 = 2.0;

/// Control segmentado.
#[derive(Debug, Clone, Copy)]
pub struct Segmented<'a> {
    /// Identificador estable (único en el panel).
    pub id: &'static str,
    /// Rectángulo total (diseño).
    pub rect: DesignRect,
    /// Nombre de cada opción (texto del segmento y de accesibilidad / ayuda).
    pub options: &'a [&'static str],
    /// Color del segmento activo.
    pub accent: Color32,
}

/// Rectángulo (diseño) del segmento `index` de `count`.
pub fn segment_rect(rect: DesignRect, index: u8, count: u8) -> DesignRect {
    let cell = rect.column(index, count);
    DesignRect::new(
        cell.x + SEGMENT_GAP / 2.0,
        cell.y,
        cell.w - SEGMENT_GAP,
        cell.h,
    )
}

impl Segmented<'_> {
    /// Dibuja el control con el nombre de cada opción como texto.
    /// Devuelve el índice pulsado, si se pulsó uno distinto del activo.
    pub fn show(&self, ui: &Ui, layout: &Layout, selected: u8) -> Option<u8> {
        self.show_with(
            ui,
            layout,
            selected,
            false,
            |painter, rect, index, color| {
                let label = self.options.get(usize::from(index)).copied().unwrap_or("");
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(layout.len(FONT_VALUE)),
                    color,
                );
            },
        )
    }

    /// Como [`Segmented::show`], pero cada segmento lo dibuja `paint` (iconos). Con
    /// `tooltips` el nombre de la opción aparece como ayuda al pasar el puntero.
    pub fn show_with(
        &self,
        ui: &Ui,
        layout: &Layout,
        selected: u8,
        tooltips: bool,
        paint: impl Fn(&Painter, Rect, u8, Color32),
    ) -> Option<u8> {
        let count = u8::try_from(self.options.len()).unwrap_or(u8::MAX);
        let mut clicked = None;
        for (index, name) in (0..count).zip(self.options.iter().copied()) {
            let screen = segment_rect(self.rect, index, count).to_screen(layout);
            let id = ui.scope_id().with((self.id, index));
            let mut response = ui.interact(screen, id, Sense::click());
            if tooltips {
                response = response.on_hover_text(name);
            }
            let is_selected = index == selected;
            response
                .widget_info(|| WidgetInfo::selected(Role::RadioButton, true, is_selected, name));
            if response.clicked() && !is_selected {
                clicked = Some(index);
            }
            let (fill, color) = if is_selected {
                (self.accent, TEXT_ON_ACCENT)
            } else if response.hovered() {
                (CONTROL_HOVER, TEXT)
            } else {
                (CONTROL, TEXT_DIM)
            };
            let painter = ui.painter();
            painter.rect_filled(screen, layout.len(RADIUS_CONTROL), fill);
            paint(painter, screen, index, color);
        }
        clicked
    }
}

/// Texto auxiliar a la derecha de un control segmentado (p. ej. el contador de voces).
pub fn caption(painter: &Painter, layout: &Layout, rect: DesignRect, content: &str) {
    text(
        painter,
        layout,
        (rect.right() + 10.0, rect.y + rect.h / 2.0),
        Align2::LEFT_CENTER,
        content,
        FONT_VALUE,
        TEXT_DIM,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_split_the_rect_without_overlap() {
        let rect = DesignRect::new(10.0, 0.0, 120.0, 28.0);
        let segments: Vec<_> = (0..3).map(|i| segment_rect(rect, i, 3)).collect();
        for pair in segments.windows(2) {
            assert!(pair[0].right() < pair[1].x, "hay separación");
        }
        for segment in &segments {
            assert!(rect.contains_rect(segment));
            assert!((segment.w - 38.0).abs() < 1e-4);
        }
    }
}
