//! Rejilla del estudio (spec 010, FR-1072): toda posición del panel de Sinte Studio sale de aquí.
//! Mismo margen, separación, título y fila de perillas que Sinte.
//!
//! ```text
//! HEADER (marca · ◀ proyecto ▶ OPEN NEW SAVE EXPORT · estado) ─────────────────────────
//! TRANSPORT (⏮ PLAY REC METRO · posición · TEMPO · + SINTE + DRUMS + SAMPLER − TRACK · UNDO REDO DUP DEL)
//! ARRANGE: una fila por ranura (nombre, M, S, EDIT) │ regla + carriles con clips (16 compases)
//! MIXER: una tira por ranura (VOLUME, PAN, medidor) + MASTER
//! ```
//! En la vista EDIT, la zona de ARRANGE + MIXER ([`EDITOR`]) muestra el panel del instrumento.

use super::{DesignRect, GAP, HEADER_H, KNOB_ROW_H, MARGIN, TITLE_H};
use sinte_core::constants::STUDIO_MAX_TRACKS;

/// Ancho del lienzo del estudio.
pub const CANVAS_W: f32 = 1_280.0;
/// Alto del lienzo del estudio.
pub const CANVAS_H: f32 = 760.0;

const INNER_W: f32 = CANVAS_W - 2.0 * MARGIN;
const TRANSPORT_Y: f32 = HEADER_H + GAP;
const TRANSPORT_H: f32 = TITLE_H + KNOB_ROW_H;
const ARRANGE_Y: f32 = TRANSPORT_Y + TRANSPORT_H + GAP;
/// Alto de la regla de compases.
pub const RULER_H: f32 = 24.0;
/// Alto de una fila de pista.
pub const LANE_H: f32 = 48.0;
#[allow(clippy::cast_precision_loss)]
const LANES_H: f32 = LANE_H * STUDIO_MAX_TRACKS as f32;
const ARRANGE_H: f32 = TITLE_H + RULER_H + LANES_H + 8.0;
const MIXER_Y: f32 = ARRANGE_Y + ARRANGE_H + GAP;
const MIXER_H: f32 = CANVAS_H - MARGIN - MIXER_Y;

/// Alto de un botón.
pub const CONTROL_H: f32 = 28.0;
/// Compases visibles en la línea de tiempo.
pub const VISIBLE_BARS: u64 = 16;

/// Cabecera.
pub const HEADER: DesignRect = DesignRect::new(0.0, 0.0, CANVAS_W, HEADER_H);
/// Módulo TRANSPORT.
pub const TRANSPORT: DesignRect = DesignRect::new(MARGIN, TRANSPORT_Y, INNER_W, TRANSPORT_H);
/// Módulo ARRANGE.
pub const ARRANGE: DesignRect = DesignRect::new(MARGIN, ARRANGE_Y, INNER_W, ARRANGE_H);
/// Módulo MIXER.
pub const MIXER: DesignRect = DesignRect::new(MARGIN, MIXER_Y, INNER_W, MIXER_H);
/// Zona del panel incrustado en la vista EDIT.
pub const EDITOR: DesignRect =
    DesignRect::new(MARGIN, ARRANGE_Y, INNER_W, CANVAS_H - MARGIN - ARRANGE_Y);

/// Módulos del estudio, para los tests de solape.
pub const MODULES: [(&str, DesignRect); 4] = [
    ("HEADER", HEADER),
    ("TRANSPORT", TRANSPORT),
    ("ARRANGE", ARRANGE),
    ("MIXER", MIXER),
];

// --- HEADER: barra de proyecto ---

const BAR_H: f32 = 26.0;
const fn header_rect(x: f32, w: f32) -> DesignRect {
    DesignRect::new(x, (HEADER_H - BAR_H) / 2.0, w, BAR_H)
}
/// Botón ◀ de proyectos.
pub const PROJECT_PREV: DesignRect = header_rect(168.0, 26.0);
/// Desplegable / campo de nombre del proyecto.
pub const PROJECT_NAME: DesignRect = header_rect(198.0, 196.0);
/// Botón ▶ (y OK al nombrar).
pub const PROJECT_NEXT: DesignRect = header_rect(398.0, 26.0);
/// Botón OPEN (y ✕ al nombrar).
pub const PROJECT_OPEN: DesignRect = header_rect(432.0, 52.0);
/// Botón NEW.
pub const PROJECT_NEW: DesignRect = header_rect(490.0, 48.0);
/// Botón SAVE.
pub const PROJECT_SAVE: DesignRect = header_rect(544.0, 52.0);
/// Botón EXPORT.
pub const PROJECT_EXPORT: DesignRect = header_rect(602.0, 64.0);
/// Borde izquierdo del bloque de estado de la cabecera.
pub const STATUS_X: f32 = 700.0;

// --- TRANSPORT ---

const BUTTON_Y: f32 = TRANSPORT.y + TITLE_H + (KNOB_ROW_H - CONTROL_H) / 2.0 - 8.0;
const fn transport_rect(x: f32, w: f32) -> DesignRect {
    DesignRect::new(TRANSPORT.x + x, BUTTON_Y, w, CONTROL_H)
}
/// ⏮ (al compás 1).
pub const RETURN: DesignRect = transport_rect(12.0, 36.0);
/// PLAY / STOP.
pub const PLAY: DesignRect = transport_rect(54.0, 64.0);
/// REC.
pub const RECORD: DesignRect = transport_rect(124.0, 56.0);
/// METRO.
pub const METRO: DesignRect = transport_rect(186.0, 64.0);
/// Lectura de la posición (compás · tiempo).
pub const POSITION: DesignRect = transport_rect(260.0, 120.0);
/// Celda de la perilla TEMPO.
pub const TEMPO_CELL: DesignRect =
    DesignRect::new(TRANSPORT.x + 392.0, TRANSPORT.y + TITLE_H, 80.0, KNOB_ROW_H);
/// + SINTE.
pub const ADD_SINTE: DesignRect = transport_rect(488.0, 64.0);
/// + DRUMS.
pub const ADD_DRUMS: DesignRect = transport_rect(558.0, 64.0);
/// + SAMPLER (spec 014).
pub const ADD_SAMPLER: DesignRect = transport_rect(628.0, 80.0);
/// + VOZ (spec 022).
pub const ADD_VOZ: DesignRect = transport_rect(714.0, 52.0);
/// − TRACK (borrar la pista seleccionada, con confirmación).
pub const REMOVE_TRACK: DesignRect = transport_rect(772.0, 80.0);
/// UNDO.
pub const UNDO: DesignRect = transport_rect(858.0, 50.0);
/// REDO.
pub const REDO: DesignRect = transport_rect(914.0, 50.0);
/// DUP.
pub const DUPLICATE: DesignRect = transport_rect(970.0, 46.0);
/// DEL.
pub const DELETE: DesignRect = transport_rect(1_022.0, 46.0);
/// CLR AUTO: borra la automatización de la pista seleccionada (spec 011).
pub const CLEAR_AUTOMATION: DesignRect = transport_rect(1_074.0, 72.0);
/// ARRANGE (volver de la vista EDIT).
pub const ARRANGE_VIEW: DesignRect = transport_rect(INNER_W - 12.0 - 96.0, 96.0);

// --- ARRANGE ---

/// Ancho de la columna de cabeceras de pista.
pub const TRACK_HEADER_W: f32 = 216.0;
const RULER_Y: f32 = ARRANGE.y + TITLE_H;
/// Primer carril.
pub const LANES_Y: f32 = RULER_Y + RULER_H;
/// Línea de tiempo: regla + carriles.
pub const TIMELINE: DesignRect = DesignRect::new(
    ARRANGE.x + TRACK_HEADER_W + GAP,
    RULER_Y,
    ARRANGE.w - TRACK_HEADER_W - 2.0 * GAP,
    RULER_H + LANES_H,
);
/// Regla de compases.
pub const RULER: DesignRect = DesignRect::new(TIMELINE.x, RULER_Y, TIMELINE.w, RULER_H);
/// ◀ de la vista (compases anteriores).
pub const SCROLL_PREV: DesignRect = DesignRect::new(ARRANGE.x + 8.0, RULER_Y - 2.0, 28.0, 26.0);
/// ▶ de la vista (compases siguientes).
pub const SCROLL_NEXT: DesignRect = DesignRect::new(ARRANGE.x + 40.0, RULER_Y - 2.0, 28.0, 26.0);

/// Carril de la ranura `slot` en la línea de tiempo.
pub fn lane(slot: usize) -> DesignRect {
    #[allow(clippy::cast_precision_loss)]
    let y = LANES_Y + LANE_H * slot as f32;
    DesignRect::new(TIMELINE.x, y, TIMELINE.w, LANE_H)
}

/// Cabecera (columna izquierda) de la ranura `slot`.
pub fn track_header(slot: usize) -> DesignRect {
    let lane = lane(slot);
    DesignRect::new(ARRANGE.x, lane.y, TRACK_HEADER_W, LANE_H)
}

const ROW_CONTROL_Y: f32 = (LANE_H - CONTROL_H) / 2.0;
/// Botón de nombre (seleccionar) de la ranura `slot`.
pub fn track_name(slot: usize) -> DesignRect {
    let h = track_header(slot);
    DesignRect::new(h.x + 12.0, h.y + ROW_CONTROL_Y, 88.0, CONTROL_H)
}
/// MUTE de la ranura `slot`.
pub fn track_mute(slot: usize) -> DesignRect {
    let h = track_header(slot);
    DesignRect::new(h.x + 106.0, h.y + ROW_CONTROL_Y, 28.0, CONTROL_H)
}
/// SOLO de la ranura `slot`.
pub fn track_solo(slot: usize) -> DesignRect {
    let h = track_header(slot);
    DesignRect::new(h.x + 138.0, h.y + ROW_CONTROL_Y, 28.0, CONTROL_H)
}
/// EDIT de la ranura `slot`.
pub fn track_edit(slot: usize) -> DesignRect {
    let h = track_header(slot);
    DesignRect::new(h.x + 170.0, h.y + ROW_CONTROL_Y, 42.0, CONTROL_H)
}

// --- MIXER ---

#[allow(clippy::cast_precision_loss)]
const STRIP_W: f32 = (MIXER.w - 2.0 * GAP) / (STUDIO_MAX_TRACKS + 1) as f32;
const STRIP_KNOB_W: f32 = 56.0;
const METER_W: f32 = 10.0;

/// Tira `index` (0–7 pistas, 8 = MASTER).
pub fn strip(index: usize) -> DesignRect {
    #[allow(clippy::cast_precision_loss)]
    let x = MIXER.x + GAP + STRIP_W * index as f32;
    DesignRect::new(x, MIXER.y + TITLE_H, STRIP_W, MIXER.h - TITLE_H)
}

/// Celda de la perilla VOLUME (o MASTER) de la tira `index`.
pub fn strip_volume(index: usize) -> DesignRect {
    let s = strip(index);
    DesignRect::new(
        s.x + 4.0,
        s.bottom() - KNOB_ROW_H - 4.0,
        STRIP_KNOB_W,
        KNOB_ROW_H,
    )
}

/// Celda de la perilla PAN de la tira `index`.
pub fn strip_pan(index: usize) -> DesignRect {
    let s = strip(index);
    DesignRect::new(
        s.x + 4.0 + STRIP_KNOB_W,
        s.bottom() - KNOB_ROW_H - 4.0,
        STRIP_KNOB_W,
        KNOB_ROW_H,
    )
}

/// Medidor de la tira `index`.
pub fn strip_meter(index: usize) -> DesignRect {
    let s = strip(index);
    DesignRect::new(s.right() - METER_W - 8.0, s.y + 4.0, METER_W, s.h - 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_fit_the_canvas_without_overlapping() {
        for (i, (name, rect)) in MODULES.iter().enumerate() {
            assert!(
                rect.right() <= CANVAS_W && rect.bottom() <= CANVAS_H,
                "{name}"
            );
            for (other, o) in MODULES.iter().skip(i + 1) {
                assert!(!rect.intersects(o), "{name} pisa {other}");
            }
        }
        const { assert!(MIXER.h >= TITLE_H + KNOB_ROW_H + 8.0, "caben las perillas") };
        const { assert!(EDITOR.bottom() <= CANVAS_H) };
    }

    #[test]
    fn lanes_and_strips_fill_their_modules() {
        for slot in 0..STUDIO_MAX_TRACKS {
            assert!(ARRANGE.contains_rect(&lane(slot)), "carril {slot}");
            assert!(ARRANGE.contains_rect(&track_header(slot)));
            assert!(MIXER.contains_rect(&strip(slot)));
            assert!(strip(slot).contains_rect(&strip_meter(slot)));
            assert!(!strip_pan(slot).intersects(&strip_meter(slot)));
        }
        assert!(MIXER.contains_rect(&strip(STUDIO_MAX_TRACKS)), "MASTER");
        assert!(TRANSPORT.contains_rect(&ARRANGE_VIEW));
        assert!(DELETE.right() < CLEAR_AUTOMATION.x);
        assert!(CLEAR_AUTOMATION.right() < ARRANGE_VIEW.x);
    }
}
