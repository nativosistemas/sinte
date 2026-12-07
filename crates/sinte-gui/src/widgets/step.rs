//! Celda de paso de la rejilla de la caja de ritmos (spec 009, plan «Widget nuevo»).
//!
//! Tres estados visibles (apagado, normal, acento) y el paso en curso; un clic avanza al
//! siguiente estado. Solo usa tokens de [`crate::theme`].

use crate::layout::{DesignRect, Layout};
use crate::theme::{CONTROL, CONTROL_HOVER, RADIUS_CONTROL, TEXT, TEXT_DIM, TEXT_ON_ACCENT};
use egui::{Color32, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo};
use sinte_core::drums::Step;

/// Celda de un paso.
#[derive(Debug, Clone, Copy)]
pub struct StepCell {
    /// Rectángulo (diseño).
    pub rect: DesignRect,
    /// Estado del paso.
    pub step: Step,
    /// Color de la pista (relleno de los pasos que suenan).
    pub accent: Color32,
    /// `true` si es el paso que suena ahora.
    pub playing: bool,
}

/// Colores `(relleno, marca)` de un estado; la marca es el punto central del acento.
pub fn colors(step: Step, accent: Color32, hovered: bool) -> (Color32, Option<Color32>) {
    match step {
        Step::Off if hovered => (CONTROL_HOVER, None),
        Step::Off => (CONTROL, None),
        Step::Normal => (accent, None),
        Step::Accent => (accent, Some(TEXT_ON_ACCENT)),
    }
}

/// Color del borde del paso en curso: claro sobre un paso apagado y oscuro sobre uno
/// encendido (contraste ≥ 3:1 en ambos casos).
pub fn playhead(step: Step) -> Color32 {
    match step {
        Step::Off => TEXT,
        Step::Normal | Step::Accent => TEXT_ON_ACCENT,
    }
}
/// Color del borde de los pasos que empiezan un tiempo (1, 5, 9, 13).
pub const BEAT_MARK: Color32 = TEXT_DIM;

impl StepCell {
    /// Dibuja la celda; devuelve `true` si se pulsó. `id` la distingue en el panel.
    pub fn show(&self, ui: &Ui, layout: &Layout, id: (usize, usize)) -> bool {
        let screen = self.rect.to_screen(layout);
        let response = ui.interact(screen, ui.scope_id().with(("step", id)), Sense::click());
        let name = match self.step {
            Step::Off => "paso apagado",
            Step::Normal => "paso",
            Step::Accent => "paso con acento",
        };
        response.widget_info(|| {
            WidgetInfo::selected(Role::CheckBox, true, self.step != Step::Off, name)
        });
        let (fill, mark) = colors(self.step, self.accent, response.hovered());
        let painter = ui.painter();
        let radius = layout.len(RADIUS_CONTROL);
        painter.rect_filled(screen, radius, fill);
        if let Some(mark) = mark {
            painter.circle_filled(screen.center(), layout.len(4.0), mark);
        }
        if self.playing {
            painter.rect_stroke(
                screen,
                radius,
                Stroke::new(layout.len(2.0), playhead(self.step)),
                StrokeKind::Inside,
            );
        } else if id.1.is_multiple_of(4) {
            painter.rect_stroke(
                screen,
                radius,
                Stroke::new(layout.len(1.0), BEAT_MARK),
                StrokeKind::Inside,
            );
        }
        response.clicked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{
        ACCENT_AMP, ACCENT_FILTER, ACCENT_FX, ACCENT_LFO, ACCENT_OSC, PANEL, contrast_ratio,
    };

    const ACCENTS: [Color32; 5] = [ACCENT_OSC, ACCENT_FILTER, ACCENT_AMP, ACCENT_LFO, ACCENT_FX];

    /// WCAG 2.1 AA para elementos gráficos.
    const GRAPHIC_MIN: f32 = 3.0;
    /// WCAG 2.1 AA para texto (la marca del acento es igual de pequeña).
    const TEXT_MIN: f32 = 4.5;

    #[test]
    fn states_are_distinguishable_and_readable() {
        for accent in ACCENTS {
            let (off, _) = colors(Step::Off, accent, false);
            let (on, none) = colors(Step::Normal, accent, false);
            let (_, mark) = colors(Step::Accent, accent, false);
            assert!(none.is_none());
            assert!(
                contrast_ratio(on, off) >= GRAPHIC_MIN,
                "{accent:?} sobre CONTROL"
            );
            assert!(contrast_ratio(on, PANEL) >= GRAPHIC_MIN);
            let mark = mark.unwrap_or(accent);
            assert!(
                contrast_ratio(mark, on) >= TEXT_MIN,
                "marca sobre {accent:?}"
            );
            let cursor = playhead(Step::Normal);
            assert!(
                contrast_ratio(cursor, on) >= GRAPHIC_MIN,
                "cursor sobre {accent:?}"
            );
        }
        assert!(contrast_ratio(playhead(Step::Off), CONTROL) >= GRAPHIC_MIN);
        assert!(contrast_ratio(BEAT_MARK, CONTROL) >= GRAPHIC_MIN);
    }
}
