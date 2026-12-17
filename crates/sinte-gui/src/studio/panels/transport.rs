//! Módulo TRANSPORT: ⏮, PLAY/STOP, REC, METRO, posición, TEMPO y las herramientas de pistas y
//! clips (FR-1020, FR-1003, FR-1052, FR-1053).

use crate::layout::Layout;
use crate::layout::studio::{
    ADD_DRUMS, ADD_SAMPLER, ADD_SINTE, ADD_VOZ, ARRANGE_VIEW, CLEAR_AUTOMATION, DELETE, DUPLICATE,
    METRO, PLAY, POSITION, RECORD, REDO, REMOVE_TRACK, RETURN, TEMPO_CELL, TRANSPORT, UNDO,
};
use crate::panels::Hit;
use crate::theme::{ACCENT_FX, ERROR, FONT_LABEL, OK, TEXT, WARN};
use crate::widgets::button::{Button, Glyph};
use crate::widgets::knob::{self, Knob};
use crate::widgets::{frame, paint};
use egui::{Align2, Ui};
use sinte_core::studio::{Position, StudioParamId, StudioShared, TrackKind};

/// Lo que pide el usuario desde el transporte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportAction {
    /// Al compás 1.
    ReturnToStart,
    /// PLAY / STOP.
    TogglePlay,
    /// REC.
    ToggleRecord,
    /// Añadir una pista.
    AddTrack(TrackKind),
    /// Borrar la pista seleccionada (primer clic: pide confirmación).
    RemoveTrack,
    /// Deshacer.
    Undo,
    /// Rehacer.
    Redo,
    /// Duplicar el clip seleccionado.
    Duplicate,
    /// Borrar el clip seleccionado.
    Delete,
    /// Borrar la automatización de la pista seleccionada.
    ClearAutomation,
    /// Volver a la vista ARRANGE.
    Arrange,
}

/// Estado que el transporte refleja (una instantánea por frame: los interruptores son datos).
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, Default)]
pub struct TransportView {
    /// Transporte en marcha.
    pub playing: bool,
    /// Grabando (o REC pedido).
    pub recording: bool,
    /// Posición del cursor (ticks).
    pub position: u64,
    /// Queda alguna ranura libre.
    pub can_add: bool,
    /// Hay pista seleccionada.
    pub has_track: bool,
    /// El siguiente clic en − TRACK borra.
    pub confirm_remove: bool,
    /// Hay algo que deshacer.
    pub can_undo: bool,
    /// Hay algo que rehacer.
    pub can_redo: bool,
    /// Hay clip seleccionado.
    pub has_clip: bool,
    /// La pista seleccionada tiene automatización.
    pub has_automation: bool,
    /// Vista EDIT.
    pub editing: bool,
}

/// Perilla TEMPO.
pub const TEMPO: Knob<StudioParamId> = Knob::new(StudioParamId::TEMPO, "TEMPO");

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    vec![
        ("return", RETURN),
        ("play", PLAY),
        ("record", RECORD),
        (StudioParamId::METRONOME.key(), METRO),
        (StudioParamId::TEMPO.key(), knob::hit_rect(TEMPO_CELL)),
        ("add_sinte", ADD_SINTE),
        ("add_drums", ADD_DRUMS),
        ("add_sampler", ADD_SAMPLER),
        ("add_voz", ADD_VOZ),
        ("remove_track", REMOVE_TRACK),
        ("undo", UNDO),
        ("redo", REDO),
        ("duplicate", DUPLICATE),
        ("delete", DELETE),
        ("clear_automation", CLEAR_AUTOMATION),
        ("arrange_view", ARRANGE_VIEW),
    ]
}

/// Texto de la posición («BAR 3 · 2»).
pub fn position_text(tick: u64) -> String {
    let p = Position::of(tick);
    format!("BAR {} · {}", p.bar, p.beat)
}

fn button(id: &'static str, rect: crate::layout::DesignRect, label: &'static str) -> Button {
    Button::new(id, rect, Glyph::Text(label))
}

/// Dibuja el módulo y devuelve la acción pedida.
pub fn show(
    ui: &Ui,
    layout: &Layout,
    shared: &StudioShared,
    view: TransportView,
) -> Option<TransportAction> {
    let painter = ui.painter();
    frame::module(painter, layout, TRANSPORT, Some("TRANSPORT"), ACCENT_FX);
    frame::display(painter, layout, POSITION);
    let (cx, cy) = POSITION.center();
    paint::text(
        painter,
        layout,
        (cx, cy),
        Align2::CENTER_CENTER,
        position_text(view.position),
        FONT_LABEL,
        if view.recording { ERROR } else { TEXT },
    );
    TEMPO.show(ui, layout, &shared.params, TEMPO_CELL, ACCENT_FX);
    let metro_on = shared.params.get(StudioParamId::METRONOME) >= 0.5;
    let metro = Button {
        active: metro_on.then_some(ACCENT_FX),
        ..button(StudioParamId::METRONOME.key(), METRO, "METRO")
    };
    if metro.show(ui, layout) {
        let _ = shared
            .params
            .set(StudioParamId::METRONOME, f32::from(u8::from(!metro_on)));
    }
    transport_buttons(ui, layout, view).or_else(|| tool_buttons(ui, layout, view))
}

fn transport_buttons(ui: &Ui, layout: &Layout, view: TransportView) -> Option<TransportAction> {
    let play = Button {
        active: view.playing.then_some(OK),
        ..button("play", PLAY, if view.playing { "STOP" } else { "PLAY" })
    };
    let record = Button {
        active: view.recording.then_some(ERROR),
        enabled: view.has_track || view.recording,
        ..button("record", RECORD, "REC")
    };
    let actions = [
        (
            button("return", RETURN, "|<"),
            TransportAction::ReturnToStart,
        ),
        (play, TransportAction::TogglePlay),
        (record, TransportAction::ToggleRecord),
    ];
    actions.into_iter().fold(None, |chosen, (b, action)| {
        chosen.or(b.show(ui, layout).then_some(action))
    })
}

/// Botones «+ SINTE», «+ DRUMS», «+ SAMPLER» y «+ VOZ».
fn add_buttons(view: TransportView) -> Vec<(Button, TransportAction)> {
    [
        ("add_sinte", ADD_SINTE, "+ SINTE", TrackKind::Sinte),
        ("add_drums", ADD_DRUMS, "+ DRUMS", TrackKind::Drums),
        ("add_sampler", ADD_SAMPLER, "+ SAMPLER", TrackKind::Sampler),
        ("add_voz", ADD_VOZ, "+ VOZ", TrackKind::Singer),
    ]
    .into_iter()
    .map(|(id, rect, label, kind)| {
        (
            Button {
                enabled: view.can_add,
                ..button(id, rect, label)
            },
            TransportAction::AddTrack(kind),
        )
    })
    .collect()
}

fn tool_buttons(ui: &Ui, layout: &Layout, view: TransportView) -> Option<TransportAction> {
    let enabled = |b: Button, on: bool| Button { enabled: on, ..b };
    let remove_label = if view.confirm_remove {
        "¿BORRAR?"
    } else {
        "- TRACK"
    };
    let remove = Button {
        active: view.confirm_remove.then_some(WARN),
        ..enabled(
            button("remove_track", REMOVE_TRACK, remove_label),
            view.has_track,
        )
    };
    let mut actions = add_buttons(view);
    actions.extend([
        (remove, TransportAction::RemoveTrack),
        (
            enabled(button("undo", UNDO, "UNDO"), view.can_undo),
            TransportAction::Undo,
        ),
        (
            enabled(button("redo", REDO, "REDO"), view.can_redo),
            TransportAction::Redo,
        ),
        (
            enabled(button("duplicate", DUPLICATE, "DUP"), view.has_clip),
            TransportAction::Duplicate,
        ),
        (
            enabled(button("delete", DELETE, "DEL"), view.has_clip),
            TransportAction::Delete,
        ),
        (
            enabled(
                button("clear_automation", CLEAR_AUTOMATION, "CLR AUTO"),
                view.has_automation,
            ),
            TransportAction::ClearAutomation,
        ),
    ]);
    if view.editing {
        actions.push((
            button("arrange_view", ARRANGE_VIEW, "ARRANGE"),
            TransportAction::Arrange,
        ));
    }
    actions.into_iter().fold(None, |chosen, (b, action)| {
        chosen.or(b.show(ui, layout).then_some(action))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_reads_bar_and_beat() {
        assert_eq!(position_text(0), "BAR 1 · 1");
        assert_eq!(position_text(3_840 + 960 * 2), "BAR 2 · 3");
    }
}
