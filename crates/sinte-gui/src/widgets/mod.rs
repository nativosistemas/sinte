//! Widgets dibujados a mano. Todos operan sobre un [`sinte_core::ParamStoreOf`] (DIP: la GUI no conoce
//! el backend de audio) y comparten la misma interacción (FR-015, spec 007 FR-604):
//! arrastre vertical, `Shift` = ajuste fino, rueda del ratón y doble clic o
//! `Ctrl`/`Cmd` + clic = valor por defecto.

pub mod button;
pub mod frame;
pub mod knob;
pub mod lyric;
pub mod meter;
pub mod paint;
pub mod segmented;
pub mod step;
pub mod timeline;
pub mod wave;
pub mod wave_icon;

use egui::{CursorIcon, Id, Response, Ui};
use sinte_core::{ParamStoreOf, ParamTable};

/// Píxeles de arrastre vertical que recorren todo el rango.
const DRAG_PIXELS_FULL_RANGE: f32 = 220.0;
/// Factor de precisión con `Shift`.
const FINE_DRAG_FACTOR: f32 = 0.1;
/// Píxeles de rueda que recorren todo el rango.
const SCROLL_PIXELS_FULL_RANGE: f32 = 600.0;

/// Nuevo valor normalizado tras un gesto: `delta_pixels` hacia arriba (positivo) sobre un
/// recorrido completo de `full_range_pixels`, con ajuste fino opcional. Saturado a `[0, 1]`.
pub fn nudge(base: f32, delta_pixels: f32, full_range_pixels: f32, fine: bool) -> f32 {
    let factor = if fine { FINE_DRAG_FACTOR } else { 1.0 };
    (base + delta_pixels / full_range_pixels * factor).clamp(0.0, 1.0)
}

/// Aplica la interacción estándar a un control ligado a `param`.
///
/// Mantiene un acumulador normalizado en la memoria temporal de egui para que los parámetros
/// discretos (p. ej. COARSE) avancen con arrastres lentos.
pub fn drive_param<P: ParamTable>(ui: &Ui, response: &Response, store: &ParamStoreOf<P>, param: P) {
    let spec = param.spec();
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    let (fine, command) = ui.input(|i| (i.modifiers.shift, i.modifiers.command));
    if response.double_clicked() || (response.clicked() && command) {
        store.reset(param);
        return;
    }
    let id: Id = response.id.with("normalized");
    let current = || spec.normalize(store.get(param));
    if response.drag_started() {
        ui.data_mut(|d| d.insert_temp(id, current()));
        store.begin_edit(param);
    }
    if response.drag_stopped() {
        store.end_edit(param);
    }
    let mut next = if response.dragged() {
        ui.data(|d| d.get_temp::<f32>(id)).unwrap_or_else(current)
    } else {
        current()
    };
    let before = next;
    if response.dragged() {
        next = nudge(next, -response.drag_delta().y, DRAG_PIXELS_FULL_RANGE, fine);
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        next = nudge(next, scroll, SCROLL_PIXELS_FULL_RANGE, fine);
    }
    // Igualdad exacta intencionada: sin gesto no hay nada que escribir.
    #[allow(clippy::float_cmp)]
    if next == before {
        return;
    }
    ui.data_mut(|d| d.insert_temp(id, next));
    // El store valida (NaN/rango/redondeo); un error solo puede venir de un valor no finito.
    let _ = store.set(param, spec.denormalize(next));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nudge_moves_proportionally_and_saturates() {
        assert!((nudge(0.5, 22.0, 220.0, false) - 0.6).abs() < 1e-6);
        assert!((nudge(0.5, -22.0, 220.0, false) - 0.4).abs() < 1e-6);
        assert!(
            (nudge(0.5, 22.0, 220.0, true) - 0.51).abs() < 1e-6,
            "fino = ×0,1"
        );
        assert!((nudge(0.9, 500.0, 220.0, false) - 1.0).abs() < 1e-6);
        assert!(nudge(0.1, -500.0, 220.0, false).abs() < 1e-6);
    }
}
