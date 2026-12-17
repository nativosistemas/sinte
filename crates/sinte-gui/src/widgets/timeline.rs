//! Línea de tiempo del estudio (spec 010, justificación en `plan.md`): regla de compases,
//! carriles, clips con sus notas en miniatura y cursor. Las conversiones `tick ↔ x` son puras y
//! testeadas; el pintado usa solo tokens de [`crate::theme`].

use super::paint::text;
use crate::layout::{DesignRect, Layout};
use crate::theme::{BORDER, DISPLAY_BG, DISPLAY_GRID, ERROR, FONT_SMALL, PANEL, TEXT, TEXT_DIM};
use egui::{Align2, Color32, Painter, Stroke, StrokeKind};
use sinte_core::constants::{STUDIO_MAX_BARS, TICKS_PER_BAR, TICKS_PER_BEAT};
use sinte_core::singer::SungSyllable;
use sinte_core::studio::{Clip, Lane, clip_syllables};

/// Opacidad del cuerpo de un clip.
const CLIP_OPACITY: f32 = 0.35;
/// Opacidad de las curvas de automatización.
const AUTOMATION_OPACITY: f32 = 0.8;
/// Opacidad de la toma en curso.
const TAKE_OPACITY: f32 = 0.25;
/// Margen vertical de un clip dentro de su carril.
const CLIP_INSET: f32 = 4.0;
/// Rango de notas que cubre la miniatura (de la más grave a la más aguda del clip, mínimo).
const MIN_NOTE_SPAN: u8 = 12;

/// Ventana visible de la línea de tiempo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineView {
    /// Rectángulo horizontal que ocupan los compases (diseño).
    pub x: f32,
    /// Ancho (diseño).
    pub w: f32,
    /// Primer compás visible (0-based).
    pub first_bar: u64,
    /// Compases visibles.
    pub bars: u64,
}

impl TimelineView {
    /// Ticks visibles.
    pub const fn span_ticks(&self) -> u64 {
        self.bars * TICKS_PER_BAR
    }

    /// Primer tick visible.
    pub const fn start_tick(&self) -> u64 {
        self.first_bar * TICKS_PER_BAR
    }

    /// Unidades de diseño por tick.
    fn scale(&self) -> f32 {
        // ≤ 2²¹ ticks: exacto en `f32` hasta 2²⁴.
        #[allow(clippy::cast_precision_loss)]
        let span = self.span_ticks().max(1) as f32;
        self.w / span
    }

    /// `x` de diseño de `tick` (puede caer fuera de la vista).
    pub fn x_of(&self, tick: u64) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let delta = tick as f32 - self.start_tick() as f32;
        self.x + delta * self.scale()
    }

    /// Tick bajo la `x` de diseño (saturado a la canción).
    pub fn tick_at(&self, x: f32) -> u64 {
        let ticks = ((x - self.x) / self.scale()).round();
        // Redondeado y saturado a ±2²⁴: cabe en `i64`.
        #[allow(clippy::cast_possible_truncation)]
        let ticks = ticks.clamp(-16_777_216.0, 16_777_216.0) as i64;
        let start = i64::try_from(self.start_tick()).unwrap_or(0);
        let max = i64::try_from(STUDIO_MAX_BARS * TICKS_PER_BAR).unwrap_or(i64::MAX);
        u64::try_from((start + ticks).clamp(0, max)).unwrap_or(0)
    }

    /// Ticks que mide `dx` unidades de diseño (con signo).
    pub fn ticks_for(&self, dx: f32) -> i64 {
        let ticks = (dx / self.scale()).round();
        #[allow(clippy::cast_possible_truncation)]
        let ticks = ticks.clamp(-16_777_216.0, 16_777_216.0) as i64;
        ticks
    }

    /// Rectángulo visible de un tramo `[start, end)` en `lane`, recortado a la vista.
    pub fn span_rect(&self, lane: DesignRect, start: u64, end: u64) -> Option<DesignRect> {
        let left = self.x_of(start).max(self.x);
        let right = self.x_of(end).min(self.x + self.w);
        (right > left).then(|| {
            DesignRect::new(
                left,
                lane.y + CLIP_INSET,
                right - left,
                lane.h - 2.0 * CLIP_INSET,
            )
        })
    }

    /// Primer compás que deja `tick` dentro de la vista (desplazamiento por compases).
    pub fn follow(&self, tick: u64) -> u64 {
        let bar = tick / TICKS_PER_BAR;
        let last = STUDIO_MAX_BARS.saturating_sub(self.bars);
        if bar < self.first_bar {
            bar
        } else if bar >= self.first_bar + self.bars {
            (bar + 1).saturating_sub(self.bars).min(last)
        } else {
            self.first_bar
        }
    }
}

/// Regla: número de cada compás y marcas de negra.
pub fn paint_ruler(painter: &Painter, layout: &Layout, rect: DesignRect, view: &TimelineView) {
    painter.rect_filled(rect.to_screen(layout), 0.0, PANEL);
    for bar in view.first_bar..view.first_bar + view.bars {
        let x = view.x_of(bar * TICKS_PER_BAR);
        painter.line_segment(
            [layout.pos(x, rect.y + 6.0), layout.pos(x, rect.bottom())],
            Stroke::new(layout.len(1.0), BORDER),
        );
        text(
            painter,
            layout,
            (x + 4.0, rect.y + rect.h / 2.0),
            Align2::LEFT_CENTER,
            bar + 1,
            FONT_SMALL,
            TEXT_DIM,
        );
    }
}

/// Fondo de un carril con la rejilla de compases y negras.
pub fn paint_lane(painter: &Painter, layout: &Layout, lane: DesignRect, view: &TimelineView) {
    painter.rect_filled(lane.to_screen(layout), 0.0, DISPLAY_BG);
    let beats = view.bars * (TICKS_PER_BAR / TICKS_PER_BEAT);
    for beat in 0..=beats {
        let tick = view.start_tick() + beat * TICKS_PER_BEAT;
        let x = view.x_of(tick);
        let color = if tick.is_multiple_of(TICKS_PER_BAR) {
            BORDER
        } else {
            DISPLAY_GRID
        };
        painter.line_segment(
            [layout.pos(x, lane.y), layout.pos(x, lane.bottom())],
            Stroke::new(layout.len(1.0), color),
        );
    }
    painter.line_segment(
        [
            layout.pos(lane.x, lane.bottom()),
            layout.pos(lane.right(), lane.bottom()),
        ],
        Stroke::new(layout.len(1.0), BORDER),
    );
}

/// Clip con sus notas en miniatura. Devuelve su rectángulo visible.
pub fn paint_clip(
    painter: &Painter,
    layout: &Layout,
    lane: DesignRect,
    view: &TimelineView,
    clip: &Clip,
    accent: Color32,
    selected: bool,
) -> Option<DesignRect> {
    let rect = view.span_rect(lane, clip.start(), clip.end())?;
    let screen = rect.to_screen(layout);
    let radius = layout.len(3.0);
    painter.rect_filled(screen, radius, accent.gamma_multiply(CLIP_OPACITY));
    let (border, width) = if selected { (TEXT, 2.0) } else { (accent, 1.0) };
    painter.rect_stroke(
        screen,
        radius,
        Stroke::new(layout.len(width), border),
        StrokeKind::Inside,
    );
    paint_notes(painter, layout, rect, view, clip, accent);
    paint_lyric(painter, layout, rect, view, clip);
    Some(rect)
}

/// Ancho mínimo (diseño) de una nota para escribir su sílaba encima.
const MIN_SYLLABLE_W: f32 = 14.0;

/// Sílaba de cada nota de un clip VOZ, arriba de la nota (spec 022, FR-2218).
fn paint_lyric(
    painter: &Painter,
    layout: &Layout,
    rect: DesignRect,
    view: &TimelineView,
    clip: &Clip,
) {
    if clip.lyric().is_none() {
        return;
    }
    for (note, syllable) in clip.notes().iter().zip(clip_syllables(clip)) {
        let start = clip.start() + note.offset;
        let Some(bar) = view.span_rect(rect, start, start + note.length) else {
            continue;
        };
        if bar.w < MIN_SYLLABLE_W {
            continue;
        }
        let label = match syllable {
            Some(SungSyllable::Syllable(s)) => s.text().to_owned(),
            Some(SungSyllable::Melisma) => "-".to_owned(),
            None => continue,
        };
        text(
            painter,
            layout,
            (bar.x + 2.0, rect.y + 3.0),
            Align2::LEFT_TOP,
            label,
            FONT_SMALL,
            TEXT,
        );
    }
}

fn paint_notes(
    painter: &Painter,
    layout: &Layout,
    rect: DesignRect,
    view: &TimelineView,
    clip: &Clip,
    accent: Color32,
) {
    let notes = clip.notes();
    let low = notes.iter().map(|n| n.note.value()).min().unwrap_or(0);
    let high = notes.iter().map(|n| n.note.value()).max().unwrap_or(0);
    let span = f32::from((high - low).max(MIN_NOTE_SPAN));
    let inner = rect.inset(3.0);
    for note in notes {
        let start = clip.start() + note.offset;
        let Some(bar) = view.span_rect(rect, start, start + note.length) else {
            continue;
        };
        let level = f32::from(note.note.value() - low) / span;
        let y = inner.bottom() - level * (inner.h - 2.0) - 2.0;
        let mark = DesignRect::new(bar.x, y, bar.w.max(1.5), 2.0);
        painter.rect_filled(mark.to_screen(layout), 0.0, accent);
    }
}

/// Curva de un carril de automatización (spec 011), normalizada a la altura del carril; se
/// prolonga plana antes del primer punto y tras el último, como suena.
pub fn paint_automation(
    painter: &Painter,
    layout: &Layout,
    lane: DesignRect,
    view: &TimelineView,
    automation: &Lane,
    accent: Color32,
) {
    let inner = lane.inset(CLIP_INSET);
    let y = |value: f32| inner.bottom() - automation.target.normalize(value) * inner.h;
    let (Some(first), Some(last)) = (automation.points.first(), automation.points.last()) else {
        return;
    };
    let mut points = vec![(view.x, y(first.value))];
    points.extend(
        automation
            .points
            .iter()
            .map(|p| (view.x_of(p.tick).clamp(view.x, view.x + view.w), y(p.value))),
    );
    points.push((view.x + view.w, y(last.value)));
    let screen: Vec<_> = points.iter().map(|&(x, y)| layout.pos(x, y)).collect();
    painter.add(egui::epaint::PathShape::line(
        screen,
        Stroke::new(layout.len(1.2), accent.gamma_multiply(AUTOMATION_OPACITY)),
    ));
}

/// Toma en curso: tramo translúcido rojo desde su inicio hasta el cursor.
pub fn paint_take(
    painter: &Painter,
    layout: &Layout,
    lane: DesignRect,
    view: &TimelineView,
    start: u64,
    now: u64,
) {
    if let Some(rect) = view.span_rect(lane, start, now.max(start + 1)) {
        painter.rect_filled(
            rect.to_screen(layout),
            0.0,
            ERROR.gamma_multiply(TAKE_OPACITY),
        );
    }
}

/// Cursor de reproducción sobre regla y carriles.
pub fn paint_playhead(
    painter: &Painter,
    layout: &Layout,
    area: DesignRect,
    view: &TimelineView,
    tick: u64,
    color: Color32,
) {
    let x = view.x_of(tick);
    if x < view.x || x > view.x + view.w {
        return;
    }
    painter.line_segment(
        [layout.pos(x, area.y), layout.pos(x, area.bottom())],
        Stroke::new(layout.len(1.5), color),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(first_bar: u64) -> TimelineView {
        TimelineView {
            x: 100.0,
            w: 1_024.0,
            first_bar,
            bars: 16,
        }
    }

    #[test]
    fn tick_and_x_are_inverse() {
        let v = view(0);
        assert!((v.x_of(0) - 100.0).abs() < 1e-4);
        assert!((v.x_of(TICKS_PER_BAR) - 164.0).abs() < 1e-4);
        assert_eq!(v.tick_at(164.0), TICKS_PER_BAR);
        assert_eq!(v.tick_at(0.0), 0, "antes del compás 1 satura a 0");
        let scrolled = view(4);
        assert_eq!(scrolled.tick_at(100.0), 4 * TICKS_PER_BAR);
        assert!((scrolled.x_of(5 * TICKS_PER_BAR) - 164.0).abs() < 1e-4);
        assert_eq!(v.ticks_for(-64.0), -i64::try_from(TICKS_PER_BAR).unwrap());
    }

    #[test]
    fn spans_are_clipped_to_the_view() {
        let v = view(1);
        let lane = DesignRect::new(100.0, 0.0, 1_024.0, 48.0);
        assert_eq!(
            v.span_rect(lane, 0, TICKS_PER_BAR),
            None,
            "fuera por la izquierda"
        );
        let r = v.span_rect(lane, 0, 2 * TICKS_PER_BAR).unwrap();
        assert!((r.x - 100.0).abs() < 1e-4 && (r.w - 64.0).abs() < 1e-4);
        let far = v
            .span_rect(lane, 16 * TICKS_PER_BAR, 40 * TICKS_PER_BAR)
            .unwrap();
        assert!((far.right() - 1_124.0).abs() < 1e-3);
    }

    #[test]
    fn follow_scrolls_only_when_needed() {
        let v = view(0);
        assert_eq!(v.follow(3 * TICKS_PER_BAR), 0);
        assert_eq!(v.follow(16 * TICKS_PER_BAR), 1);
        assert_eq!(view(8).follow(TICKS_PER_BAR), 1);
        assert_eq!(v.follow(10_000 * TICKS_PER_BAR), STUDIO_MAX_BARS - 16);
    }
}
