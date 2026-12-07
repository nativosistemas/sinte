//! Botón estándar del panel: texto o glifo, estados reposo / puntero / activo / desactivado.

use crate::layout::{DesignRect, Layout};
use crate::theme::{
    CONTROL, CONTROL_HOVER, FONT_VALUE, RADIUS_CONTROL, TEXT, TEXT_DIM, TEXT_ON_ACCENT,
};
use egui::{
    Align2, Color32, FontId, Painter, Pos2, Role, Sense, Shape, Stroke, Ui, WidgetInfo, vec2,
};

/// Opacidad de un botón desactivado.
const DISABLED_OPACITY: f32 = 0.4;

/// Contenido de un botón. Las flechas, la cruz y los signos se dibujan como formas: la
/// fuente por defecto de egui no incluye ◀ ▶ ✕.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Glyph {
    /// Texto.
    Text(&'static str),
    /// Triángulo hacia la izquierda.
    Prev,
    /// Triángulo hacia la derecha.
    Next,
    /// Cruz (cancelar).
    Close,
    /// Signo menos.
    Minus,
    /// Signo más.
    Plus,
}

impl Glyph {
    /// Nombre accesible del glifo.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Text(text) => text,
            Self::Prev => "Anterior",
            Self::Next => "Siguiente",
            Self::Close => "Cancelar",
            Self::Minus => "Menos",
            Self::Plus => "Más",
        }
    }
}

/// Botón dibujado a mano.
#[derive(Debug, Clone, Copy)]
pub struct Button {
    /// Identificador estable (único en el panel).
    pub id: &'static str,
    /// Rectángulo (diseño).
    pub rect: DesignRect,
    /// Contenido.
    pub glyph: Glyph,
    /// Si es `false` no responde y se dibuja atenuado.
    pub enabled: bool,
    /// Color de relleno cuando el botón está activado (conmutadores como HOLD o INVERT).
    pub active: Option<Color32>,
}

impl Button {
    /// Botón habilitado y sin estado activo.
    pub const fn new(id: &'static str, rect: DesignRect, glyph: Glyph) -> Self {
        Self {
            id,
            rect,
            glyph,
            enabled: true,
            active: None,
        }
    }

    /// Dibuja el botón; devuelve `true` si se pulsó.
    pub fn show(&self, ui: &Ui, layout: &Layout) -> bool {
        let screen = self.rect.to_screen(layout);
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(screen, ui.scope_id().with(("button", self.id)), sense);
        let (enabled, name) = (self.enabled, self.glyph.name());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
        let (fill, color) = match self.active {
            Some(accent) => (accent, TEXT_ON_ACCENT),
            None if self.enabled && response.hovered() => (CONTROL_HOVER, TEXT),
            None => (CONTROL, TEXT_DIM),
        };
        let opacity = if self.enabled { 1.0 } else { DISABLED_OPACITY };
        let painter = ui.painter();
        painter.rect_filled(
            screen,
            layout.len(RADIUS_CONTROL),
            fill.gamma_multiply(opacity),
        );
        paint_glyph(
            painter,
            layout,
            screen.center(),
            self.glyph,
            color.gamma_multiply(opacity),
        );
        self.enabled && response.clicked()
    }
}

fn paint_glyph(painter: &Painter, layout: &Layout, center: Pos2, glyph: Glyph, color: Color32) {
    let r = layout.len(4.5);
    let stroke = Stroke::new(layout.len(1.6), color);
    let triangle = |dir: f32| {
        Shape::convex_polygon(
            vec![
                center + vec2(-r * dir * 0.7, -r),
                center + vec2(r * dir * 0.8, 0.0),
                center + vec2(-r * dir * 0.7, r),
            ],
            color,
            Stroke::NONE,
        )
    };
    let bar = |d: egui::Vec2| {
        painter.line_segment([center - d, center + d], stroke);
    };
    match glyph {
        Glyph::Text(text) => {
            painter.text(
                center,
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(layout.len(FONT_VALUE)),
                color,
            );
        }
        Glyph::Next => {
            painter.add(triangle(1.0));
        }
        Glyph::Prev => {
            painter.add(triangle(-1.0));
        }
        Glyph::Close => {
            bar(vec2(r * 0.8, r * 0.8));
            bar(vec2(r * 0.8, -r * 0.8));
        }
        Glyph::Minus => bar(vec2(r, 0.0)),
        Glyph::Plus => {
            bar(vec2(r, 0.0));
            bar(vec2(0.0, r));
        }
    }
}
