//! Módulo ARRANGE: cabeceras de pista (seleccionar, M, S, EDIT) y línea de tiempo con regla,
//! carriles, clips arrastrables, toma en curso y cursor (FR-1004, FR-1050 – FR-1054).

use super::{kind_accent, track_name};
use crate::layout::studio::{
    ARRANGE, RULER, SCROLL_NEXT, SCROLL_PREV, TIMELINE, VISIBLE_BARS, lane, track_edit,
    track_header, track_mute, track_name as name_rect, track_solo,
};
use crate::layout::{DesignRect, Layout};
use crate::panels::Hit;
use crate::theme::{ACCENT_LFO, ACCENT_OSC, ERROR, FONT_SMALL, TEXT, TEXT_DIM, WARN};
use crate::widgets::button::{Button, Glyph};
use crate::widgets::timeline::{self, TimelineView};
use crate::widgets::{frame, paint};
use egui::{Align2, Sense, Ui};
use sinte_core::constants::{STUDIO_MAX_BARS, TICKS_PER_BAR};
use sinte_core::studio::time::bar_floor;
use sinte_core::studio::{Arrangement, StudioParamId, StudioShared, TrackIndex, TrackKind};

use crate::studio::session::Session;

/// Compases que se desplaza la vista con ◀ ▶.
const SCROLL_BARS: u64 = 4;
/// Píxeles de rueda por compás de desplazamiento.
const WHEEL_PIXELS_PER_BAR: f32 = 40.0;

const SELECT_IDS: [&str; 8] = [
    "track1_select",
    "track2_select",
    "track3_select",
    "track4_select",
    "track5_select",
    "track6_select",
    "track7_select",
    "track8_select",
];
const EDIT_IDS: [&str; 8] = [
    "track1_edit",
    "track2_edit",
    "track3_edit",
    "track4_edit",
    "track5_edit",
    "track6_edit",
    "track7_edit",
    "track8_edit",
];

/// Lo que pide el usuario desde ARRANGE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrangeAction {
    /// Abrir el panel del instrumento de la pista.
    Edit(TrackIndex),
    /// Llevar el cursor a `tick`.
    Locate(u64),
}

/// Arrastre de un clip en curso.
#[derive(Debug, Clone)]
struct Drag {
    clip: usize,
    /// `inicio del clip − tick bajo el puntero` al empezar.
    grab: i64,
    before: Arrangement,
}

/// Estado de la vista.
#[derive(Debug, Clone, Default)]
pub struct ArrangeState {
    first_bar: u64,
    wheel: f32,
    drag: Option<Drag>,
}

impl ArrangeState {
    /// Ventana visible.
    pub fn view(&self) -> TimelineView {
        TimelineView {
            x: TIMELINE.x,
            w: TIMELINE.w,
            first_bar: self.first_bar,
            bars: VISIBLE_BARS,
        }
    }

    /// Desplaza la vista `bars` compases (con signo), dentro de la canción.
    pub fn scroll(&mut self, bars: i64) {
        let last = STUDIO_MAX_BARS - VISIBLE_BARS;
        let first = i64::try_from(self.first_bar).unwrap_or(0) + bars;
        self.first_bar = u64::try_from(first.max(0)).unwrap_or(0).min(last);
    }

    /// Sigue al cursor (mientras suena), salvo durante un arrastre.
    pub fn follow(&mut self, tick: u64) {
        if self.drag.is_none() {
            self.first_bar = self.view().follow(tick);
        }
    }

    /// Vuelve al compás 1.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Zonas interactivas fijas (cabeceras de pista y desplazamiento).
pub fn hit_rects() -> Vec<Hit> {
    let mut hits = vec![("scroll_prev", SCROLL_PREV), ("scroll_next", SCROLL_NEXT)];
    for t in TrackIndex::all() {
        let i = t.get();
        hits.push((SELECT_IDS.get(i).copied().unwrap_or(""), name_rect(i)));
        hits.push((StudioParamId::mute(t).key(), track_mute(i)));
        hits.push((StudioParamId::solo(t).key(), track_solo(i)));
        hits.push((EDIT_IDS.get(i).copied().unwrap_or(""), track_edit(i)));
    }
    hits
}

/// Datos de la reproducción que la vista refleja.
#[derive(Debug, Clone, Copy)]
pub struct Playback {
    /// Cursor (ticks).
    pub position: u64,
    /// Toma en curso: pista e inicio.
    pub take: Option<(TrackIndex, u64)>,
}

/// Dibuja el módulo y procesa su interacción.
pub fn show(
    ui: &Ui,
    layout: &Layout,
    shared: &StudioShared,
    session: &mut Session,
    state: &mut ArrangeState,
    playback: Playback,
) -> Option<ArrangeAction> {
    frame::module(ui.painter(), layout, ARRANGE, Some("ARRANGE"), ACCENT_LFO);
    scroll_controls(ui, layout, state);
    let view = state.view();
    let mut action = ruler(ui, layout, &view);
    for track in TrackIndex::all() {
        let edit = track_row(ui, layout, shared, session, state, track);
        action = action.or(edit);
    }
    if let Some((track, start)) = playback.take {
        timeline::paint_take(
            ui.painter(),
            layout,
            lane(track.get()),
            &view,
            start,
            playback.position,
        );
    }
    let color = if playback.take.is_some() { ERROR } else { TEXT };
    timeline::paint_playhead(
        ui.painter(),
        layout,
        TIMELINE,
        &view,
        playback.position,
        color,
    );
    action
}

fn scroll_controls(ui: &Ui, layout: &Layout, state: &mut ArrangeState) {
    if Button::new("scroll_prev", SCROLL_PREV, Glyph::Prev).show(ui, layout) {
        state.scroll(-i64::try_from(SCROLL_BARS).unwrap_or(1));
    }
    if Button::new("scroll_next", SCROLL_NEXT, Glyph::Next).show(ui, layout) {
        state.scroll(i64::try_from(SCROLL_BARS).unwrap_or(1));
    }
    let view = state.view();
    let range = format!("{}–{}", view.first_bar + 1, view.first_bar + view.bars);
    paint::text(
        ui.painter(),
        layout,
        (SCROLL_NEXT.right() + 10.0, SCROLL_NEXT.center().1),
        Align2::LEFT_CENTER,
        range,
        FONT_SMALL,
        TEXT_DIM,
    );
    let area = TIMELINE.to_screen(layout);
    let hovered = ui.rect_contains_pointer(area);
    if hovered {
        let (dx, dy) = ui.input(|i| (i.smooth_scroll_delta.x, i.smooth_scroll_delta.y));
        state.wheel += if dx.abs() > dy.abs() { -dx } else { -dy };
        while state.wheel.abs() >= WHEEL_PIXELS_PER_BAR {
            let step = if state.wheel > 0.0 { 1 } else { -1 };
            state.scroll(step);
            state.wheel -= WHEEL_PIXELS_PER_BAR * f32::from(i8::try_from(step).unwrap_or(1));
        }
    }
}

fn ruler(ui: &Ui, layout: &Layout, view: &TimelineView) -> Option<ArrangeAction> {
    timeline::paint_ruler(ui.painter(), layout, RULER, view);
    let response = ui.interact(
        RULER.to_screen(layout),
        ui.scope_id().with("ruler"),
        Sense::click(),
    );
    let pos = response
        .interact_pointer_pos()
        .filter(|_| response.clicked())?;
    let (x, _) = layout.to_design(pos);
    Some(ArrangeAction::Locate(bar_floor(view.tick_at(x))))
}

fn track_row(
    ui: &Ui,
    layout: &Layout,
    shared: &StudioShared,
    session: &mut Session,
    state: &mut ArrangeState,
    track: TrackIndex,
) -> Option<ArrangeAction> {
    let index = track.get();
    let lane_rect = lane(index);
    let view = state.view();
    timeline::paint_lane(ui.painter(), layout, lane_rect, &view);
    let Some(kind) = shared.slot(track).kind() else {
        let header = track_header(index);
        paint::text(
            ui.painter(),
            layout,
            (header.x + 16.0, header.center().1),
            Align2::LEFT_CENTER,
            "—",
            FONT_SMALL,
            TEXT_DIM,
        );
        return None;
    };
    let lane_response = ui.interact(
        lane_rect.to_screen(layout),
        ui.scope_id().with(("lane", index)),
        Sense::click(),
    );
    if lane_response.clicked() {
        shared.select(Some(track));
        session.select(None);
    }
    clips(ui, layout, shared, session, state, track, kind);
    for lane in session
        .arrangement()
        .lanes()
        .iter()
        .filter(|l| l.track == track)
    {
        timeline::paint_automation(
            ui.painter(),
            layout,
            lane_rect,
            &view,
            lane,
            super::kind_accent(kind),
        );
    }
    header(ui, layout, shared, track, kind)
}

fn header(
    ui: &Ui,
    layout: &Layout,
    shared: &StudioShared,
    track: TrackIndex,
    kind: TrackKind,
) -> Option<ArrangeAction> {
    let index = track.get();
    let accent = kind_accent(kind);
    let h = track_header(index);
    let mark = DesignRect::new(h.x + 4.0, h.y + 12.0, 3.0, h.h - 24.0);
    ui.painter()
        .rect_filled(mark.to_screen(layout), layout.len(1.5), accent);
    let selected = shared.selected() == Some(track);
    let name = Button {
        active: selected.then_some(accent),
        ..Button::new(
            SELECT_IDS.get(index).copied().unwrap_or(""),
            name_rect(index),
            Glyph::Text(""),
        )
    };
    if name.show(ui, layout) {
        shared.select(Some(track));
    }
    let (cx, cy) = name_rect(index).center();
    paint::text(
        ui.painter(),
        layout,
        (cx, cy),
        Align2::CENTER_CENTER,
        track_name(track, kind),
        FONT_SMALL,
        if selected {
            crate::theme::TEXT_ON_ACCENT
        } else {
            TEXT
        },
    );
    for (id, rect, label, color) in [
        (StudioParamId::mute(track), track_mute(index), "M", WARN),
        (
            StudioParamId::solo(track),
            track_solo(index),
            "S",
            ACCENT_OSC,
        ),
    ] {
        let on = shared.params.get(id) >= 0.5;
        let toggle = Button {
            active: on.then_some(color),
            ..Button::new(id.key(), rect, Glyph::Text(label))
        };
        if toggle.show(ui, layout) {
            let _ = shared.params.set(id, f32::from(u8::from(!on)));
        }
    }
    let edit = Button::new(
        EDIT_IDS.get(index).copied().unwrap_or(""),
        track_edit(index),
        Glyph::Text("EDIT"),
    );
    edit.show(ui, layout).then_some(ArrangeAction::Edit(track))
}

fn clips(
    ui: &Ui,
    layout: &Layout,
    shared: &StudioShared,
    session: &mut Session,
    state: &mut ArrangeState,
    track: TrackIndex,
    kind: TrackKind,
) {
    let view = state.view();
    let lane_rect = lane(track.get());
    let accent = kind_accent(kind);
    let count = session.arrangement().clips().len();
    for i in 0..count {
        let Some(clip) = session.arrangement().get(i).filter(|c| c.track() == track) else {
            continue;
        };
        let selected = session.selected() == Some(i);
        let painted = timeline::paint_clip(
            ui.painter(),
            layout,
            lane_rect,
            &view,
            clip,
            accent,
            selected,
        );
        let Some(rect) = painted else { continue };
        let start = clip.start();
        let response = ui.interact(
            rect.to_screen(layout),
            ui.scope_id().with(("clip", i)),
            Sense::click_and_drag(),
        );
        let pointer_tick = response
            .interact_pointer_pos()
            .map(|p| view.tick_at(layout.to_design(p).0));
        if response.clicked() || response.drag_started() {
            session.select(Some(i));
            shared.select(Some(track));
        }
        if response.drag_started()
            && let Some(tick) = pointer_tick
        {
            let grab = i64::try_from(start).unwrap_or(0) - i64::try_from(tick).unwrap_or(0);
            state.drag = Some(Drag {
                clip: i,
                grab,
                before: session.arrangement().clone(),
            });
        }
        drag_clip(session, state, &response, pointer_tick, i);
    }
}

fn drag_clip(
    session: &mut Session,
    state: &mut ArrangeState,
    response: &egui::Response,
    pointer_tick: Option<u64>,
    clip: usize,
) {
    let Some(drag) = state.drag.as_ref().filter(|d| d.clip == clip) else {
        return;
    };
    if response.dragged()
        && let Some(tick) = pointer_tick
    {
        let target = i64::try_from(tick).unwrap_or(0) + drag.grab;
        session.drag_to(clip, u64::try_from(target.max(0)).unwrap_or(0));
    }
    if response.drag_stopped()
        && let Some(drag) = state.drag.take()
    {
        session.finish_move(drag.before);
    }
}

/// Compases de un clip, para los mensajes.
pub const fn bars_of(ticks: u64) -> u64 {
    ticks / TICKS_PER_BAR
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolling_stays_inside_the_song() {
        let mut s = ArrangeState::default();
        s.scroll(-3);
        assert_eq!(s.view().first_bar, 0);
        s.scroll(10_000);
        assert_eq!(s.view().first_bar, STUDIO_MAX_BARS - VISIBLE_BARS);
        s.reset();
        s.follow(20 * TICKS_PER_BAR);
        assert_eq!(s.view().first_bar, 5);
    }

    #[test]
    fn every_row_has_unique_ids() {
        let hits = hit_rects();
        let mut names: Vec<_> = hits.iter().map(|(n, _)| *n).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), hits.len());
        assert_eq!(bars_of(2 * TICKS_PER_BAR), 2);
    }
}
