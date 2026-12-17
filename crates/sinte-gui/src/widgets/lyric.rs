//! Campo de la letra de Sinte Voz (`LyricField`, spec 022, justificado en el plan).
//!
//! Arriba, la letra se edita con un `TextEdit` multilínea que toma colores y tipografía del tema.
//! Abajo, una tira muestra las sílabas que se cantan, separadas por `·`: la actual con el fondo
//! del acento del módulo, las ya cantadas en `TEXT_DIM`. Tiene zona interactiva (la de edición):
//! entra en `hit_rects()`.

use crate::layout::{DesignRect, Layout};
use crate::theme::{CONTROL, FONT_LABEL, RADIUS_CONTROL, TEXT, TEXT_DIM, TEXT_ON_ACCENT};
use egui::{Align2, Color32, FontId, TextEdit, Ui};

/// Alto de la tira de sílabas.
pub const STRIP_H: f32 = 26.0;
/// Separación entre la edición y la tira.
const STRIP_GAP: f32 = 6.0;
/// Ancho aproximado de un carácter de la tira (para elegir qué sílabas caben).
const CHAR_W: f32 = 7.0;
/// Separación entre sílabas de la tira.
const SYLLABLE_GAP: f32 = 14.0;

/// Zona de edición de un campo en `rect`.
pub const fn edit_rect(rect: DesignRect) -> DesignRect {
    DesignRect::new(rect.x, rect.y, rect.w, rect.h - STRIP_H - STRIP_GAP)
}

/// Tira de sílabas de un campo en `rect`.
pub const fn strip_rect(rect: DesignRect) -> DesignRect {
    DesignRect::new(rect.x, rect.y + rect.h - STRIP_H, rect.w, STRIP_H)
}

/// Campo de letra.
#[derive(Debug, Clone, Copy)]
pub struct LyricField {
    /// Identificador estable.
    pub id: &'static str,
    /// Rectángulo (diseño).
    pub rect: DesignRect,
    /// Acento del módulo.
    pub accent: Color32,
}

/// Lo que pasó en el campo en este frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LyricResponse {
    /// El texto cambió.
    pub changed: bool,
    /// El campo tiene el foco del teclado (el teclado no toca notas).
    pub focused: bool,
}

/// Primera sílaba que se dibuja para que la actual quede a la vista.
pub fn first_visible(syllables: &[String], current: Option<usize>, width: f32) -> usize {
    let Some(current) = current else {
        return 0;
    };
    let mut used = 0.0;
    let mut first = current.min(syllables.len().saturating_sub(1));
    // Hacia atrás desde la actual, hasta llenar la mitad de la tira.
    while first > 0 {
        let w = syllables
            .get(first - 1)
            .map_or(0.0, |s| text_width(s) + SYLLABLE_GAP);
        if used + w > width / 2.0 {
            break;
        }
        used += w;
        first -= 1;
    }
    first
}

fn text_width(text: &str) -> f32 {
    let chars = u16::try_from(text.chars().count()).unwrap_or(u16::MAX);
    f32::from(chars) * CHAR_W
}

impl LyricField {
    /// Dibuja el campo. `syllables` son los textos de las sílabas; `current`, la que se canta.
    pub fn show(
        &self,
        ui: &mut Ui,
        layout: &Layout,
        text: &mut String,
        syllables: &[String],
        current: Option<usize>,
    ) -> LyricResponse {
        let edit = edit_rect(self.rect);
        let painter = ui.painter().clone();
        painter.rect_filled(edit.to_screen(layout), layout.len(RADIUS_CONTROL), CONTROL);
        let response = ui.put(
            edit.inset(4.0).to_screen(layout),
            TextEdit::multiline(text)
                .id_salt(("lyric", self.id))
                .frame(egui::Frame::NONE)
                .hint_text("Escribe la letra: ca-sa, a - - mor, la_a-mo")
                .font(FontId::proportional(layout.len(FONT_LABEL)))
                .desired_width(f32::INFINITY),
        );
        self.paint_strip(&painter, layout, syllables, current);
        LyricResponse {
            changed: response.changed(),
            focused: response.has_focus(),
        }
    }

    fn paint_strip(
        &self,
        painter: &egui::Painter,
        layout: &Layout,
        syllables: &[String],
        current: Option<usize>,
    ) {
        let strip = strip_rect(self.rect);
        painter.rect_filled(strip.to_screen(layout), layout.len(RADIUS_CONTROL), CONTROL);
        let font = FontId::proportional(layout.len(FONT_LABEL));
        let mut x = strip.x + 8.0;
        let y = strip.y + strip.h / 2.0;
        let start = first_visible(syllables, current, strip.w);
        for (i, syllable) in syllables.iter().enumerate().skip(start) {
            let w = text_width(syllable).max(CHAR_W);
            if x + w > strip.right() - 8.0 {
                break;
            }
            let is_current = current == Some(i);
            let color = match current {
                Some(c) if i < c => TEXT_DIM,
                _ if is_current => TEXT_ON_ACCENT,
                _ => TEXT,
            };
            if is_current {
                let bg = DesignRect::new(x - 4.0, strip.y + 3.0, w + 8.0, strip.h - 6.0);
                painter.rect_filled(
                    bg.to_screen(layout),
                    layout.len(RADIUS_CONTROL),
                    self.accent,
                );
            }
            painter.text(
                layout.pos(x, y),
                Align2::LEFT_CENTER,
                syllable,
                font.clone(),
                color,
            );
            x += w + SYLLABLE_GAP;
        }
    }

    /// Zona interactiva (la de edición).
    pub const fn hit_rect(&self) -> DesignRect {
        edit_rect(self.rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_and_strip_split_the_field() {
        let r = DesignRect::new(0.0, 0.0, 400.0, 80.0);
        assert!(!edit_rect(r).intersects(&strip_rect(r)));
        assert!(r.contains_rect(&edit_rect(r)) && r.contains_rect(&strip_rect(r)));
    }

    #[test]
    fn the_current_syllable_stays_in_view() {
        let syllables: Vec<String> = (0..100).map(|i| format!("s{i}")).collect();
        assert_eq!(first_visible(&syllables, None, 400.0), 0);
        assert_eq!(first_visible(&syllables, Some(0), 400.0), 0);
        let first = first_visible(&syllables, Some(80), 400.0);
        assert!(first > 60 && first <= 80, "{first}");
    }
}
