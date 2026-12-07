//! Rejilla de la caja de ritmos (spec 009, FR-930): toda posición del panel de Sinte Drums
//! sale de aquí. Mismo margen, separación, título y fila de perillas que Sinte.
//!
//! ```text
//! HEADER ─────────────────────────────────────────────────────────────
//! SEQUENCER (SEQ PLAY CLEAR COPY PASTE · PATTERN 1–16 · TEMPO SWING ACCENT) │ OUTPUT
//! GRID: una fila por pista (nombre, tecla, MUTE, SOLO, 16 pasos)
//! INSTRUMENTS: una columna por pista (sonido + LEVEL / PAN)
//! ```

use super::{DesignRect, GAP, HEADER_H, KNOB_ROW_H, MARGIN, TITLE_H};
use sinte_core::constants::{DRUM_STEPS, DRUM_TRACKS};

/// Ancho del lienzo de la caja.
pub const CANVAS_W: f32 = 1_120.0;
/// Alto del lienzo de la caja.
pub const CANVAS_H: f32 = 760.0;

const INNER_W: f32 = CANVAS_W - 2.0 * MARGIN;
const SEQ_Y: f32 = HEADER_H + GAP;
const SEQ_H: f32 = 112.0;
const OUTPUT_W: f32 = 200.0;
const GRID_Y: f32 = SEQ_Y + SEQ_H + GAP;
const GRID_H: f32 = 288.0;
const INSTR_Y: f32 = GRID_Y + GRID_H + GAP;
const INSTR_H: f32 = CANVAS_H - MARGIN - INSTR_Y;

/// Alto de un botón o de un control segmentado.
pub const CONTROL_H: f32 = 28.0;

/// Cabecera (marca, presets, estado).
pub const HEADER: DesignRect = DesignRect::new(0.0, 0.0, CANVAS_W, HEADER_H);
/// Módulo SEQUENCER.
pub const SEQUENCER: DesignRect = DesignRect::new(MARGIN, SEQ_Y, INNER_W - OUTPUT_W - GAP, SEQ_H);
/// Módulo OUTPUT.
pub const OUTPUT: DesignRect =
    DesignRect::new(CANVAS_W - MARGIN - OUTPUT_W, SEQ_Y, OUTPUT_W, SEQ_H);
/// Módulo de la rejilla de pasos.
pub const GRID: DesignRect = DesignRect::new(MARGIN, GRID_Y, INNER_W, GRID_H);
/// Zona de las columnas de instrumentos.
pub const INSTRUMENTS: DesignRect = DesignRect::new(MARGIN, INSTR_Y, INNER_W, INSTR_H);

/// Módulos de la caja, para los tests de solape.
pub const MODULES: [(&str, DesignRect); 5] = [
    ("HEADER", HEADER),
    ("SEQUENCER", SEQUENCER),
    ("OUTPUT", OUTPUT),
    ("GRID", GRID),
    ("INSTRUMENTS", INSTRUMENTS),
];

// --- SEQUENCER ---

const SEQ_TOP: f32 = SEQUENCER.y + TITLE_H + 6.0;
const BUTTON_GAP: f32 = 8.0;

/// Botón `index` de la fila de transporte (SEQ, PLAY, CLEAR, COPY, PASTE).
pub const fn transport_button(index: usize) -> DesignRect {
    /// Ancho de los botones de texto corto.
    const NARROW: f32 = 56.0;
    /// Ancho de PLAY / STOP / HOST.
    const PLAY_W: f32 = 64.0;
    let (x, w) = match index {
        0 => (0.0, NARROW),
        1 => (NARROW + BUTTON_GAP, PLAY_W),
        2..=4 => {
            #[allow(clippy::cast_precision_loss)]
            let after_play = (index - 2) as f32;
            (
                NARROW + PLAY_W + 2.0 * BUTTON_GAP + after_play * (NARROW + BUTTON_GAP),
                NARROW,
            )
        }
        _ => (0.0, 0.0),
    };
    DesignRect::new(SEQUENCER.x + MARGIN + x, SEQ_TOP, w, CONTROL_H)
}

/// Ancho de cada segmento del selector de patrón.
const PATTERN_SEGMENT_W: f32 = 27.0;
/// Selector de patrón 1–16.
pub const PATTERN: DesignRect = DesignRect::new(
    SEQUENCER.x + MARGIN,
    SEQ_TOP + CONTROL_H + 6.0,
    PATTERN_SEGMENT_W * 16.0,
    CONTROL_H,
);
/// Fila de perillas TEMPO, SWING y ACCENT.
pub const SEQ_KNOBS: DesignRect = DesignRect::new(
    PATTERN.x + PATTERN.w + 2.0 * MARGIN,
    SEQUENCER.y + SEQUENCER.h - KNOB_ROW_H - 6.0,
    3.0 * 72.0,
    KNOB_ROW_H,
);

// --- OUTPUT ---

/// Celda de la perilla VOLUME.
pub const VOLUME_CELL: DesignRect = DesignRect::new(
    OUTPUT.x + GAP,
    OUTPUT.y + OUTPUT.h - KNOB_ROW_H - 6.0,
    92.0,
    KNOB_ROW_H,
);
/// Recuadro del medidor de salida.
pub const METER: DesignRect = DesignRect::new(
    OUTPUT.x + OUTPUT.w - MARGIN - 70.0,
    OUTPUT.y + TITLE_H + 6.0,
    70.0,
    OUTPUT.h - TITLE_H - 12.0,
);

// --- GRID ---

/// Separación vertical entre filas de la rejilla.
const ROW_PITCH: f32 = 32.0;
const ROWS_Y: f32 = GRID.y + TITLE_H + 4.0;
/// Columna del nombre de la pista y su tecla.
const LABEL_X: f32 = GRID.x + MARGIN;
const MUTE_X: f32 = GRID.x + 108.0;
const SOLO_X: f32 = MUTE_X + 36.0;
/// Ancho de MUTE y SOLO.
const TOGGLE_W: f32 = 30.0;
const CELLS_X: f32 = GRID.x + 196.0;
/// Paso horizontal entre celdas y hueco extra cada 4 pasos.
const CELL_PITCH: f32 = 54.0;
const BEAT_GAP: f32 = 6.0;
const CELL_W: f32 = 50.0;

/// Fila (diseño) de la pista `track` (0..8).
pub const fn grid_row(track: usize) -> DesignRect {
    #[allow(clippy::cast_precision_loss)]
    let y = ROWS_Y + track as f32 * ROW_PITCH;
    DesignRect::new(GRID.x, y, GRID.w, CONTROL_H)
}

/// Punto de anclaje (diseño) del nombre de la pista.
pub const fn track_label(track: usize) -> (f32, f32) {
    let row = grid_row(track);
    (LABEL_X, row.y + row.h / 2.0)
}

/// Botón MUTE de una pista.
pub const fn mute_button(track: usize) -> DesignRect {
    DesignRect::new(MUTE_X, grid_row(track).y, TOGGLE_W, CONTROL_H)
}

/// Botón SOLO de una pista.
pub const fn solo_button(track: usize) -> DesignRect {
    DesignRect::new(SOLO_X, grid_row(track).y, TOGGLE_W, CONTROL_H)
}

/// Celda del paso `step` (0..16) de la pista `track`.
pub const fn step_cell(track: usize, step: usize) -> DesignRect {
    #[allow(clippy::cast_precision_loss)]
    let x = CELLS_X + step as f32 * CELL_PITCH + (step / 4) as f32 * BEAT_GAP;
    DesignRect::new(x, grid_row(track).y, CELL_W, CONTROL_H)
}

// --- INSTRUMENTS ---

/// Columna (módulo con título) del instrumento `track`.
pub const fn instrument_column(track: usize) -> DesignRect {
    #[allow(clippy::cast_precision_loss)]
    let tracks = DRUM_TRACKS as f32;
    let w = (INSTRUMENTS.w - (tracks - 1.0) * GAP) / tracks;
    #[allow(clippy::cast_precision_loss)]
    let x = INSTRUMENTS.x + track as f32 * (w + GAP);
    DesignRect::new(x, INSTRUMENTS.y, w, INSTRUMENTS.h)
}

/// Celda de perilla `index` de la columna `track`: los controles de sonido de 2 en 2 desde
/// arriba; LEVEL y PAN (`index` 100 y 101) en la última fila.
pub const fn instrument_cell(track: usize, index: usize) -> DesignRect {
    let column = instrument_column(track);
    let half = (column.w - 2.0 * GAP) / 2.0;
    let (row, col) = if index >= 100 {
        (2, index - 100)
    } else {
        (index / 2, index % 2)
    };
    let y = if row == 2 {
        column.y + column.h - KNOB_ROW_H - 6.0
    } else {
        #[allow(clippy::cast_precision_loss)]
        let r = row as f32;
        column.y + TITLE_H + 4.0 + r * KNOB_ROW_H
    };
    #[allow(clippy::cast_precision_loss)]
    let x = column.x + GAP + col as f32 * half;
    DesignRect::new(x, y, half, KNOB_ROW_H)
}

/// Pasos por fila (comprobación en compilación de la rejilla).
const _: () = assert!(DRUM_STEPS == 16);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::MIN_HIT_SIZE;

    const CANVAS: DesignRect = DesignRect::new(0.0, 0.0, CANVAS_W, CANVAS_H);

    #[test]
    fn modules_fit_without_overlap() {
        for (i, (name, rect)) in MODULES.iter().enumerate() {
            assert!(CANVAS.contains_rect(rect), "{name} se sale del lienzo");
            for (other_name, other) in MODULES.iter().skip(i + 1) {
                assert!(!rect.intersects(other), "{name} pisa {other_name}");
            }
        }
        assert!((INSTRUMENTS.bottom() + MARGIN - CANVAS_H).abs() < 1e-3);
        assert!((OUTPUT.right() + MARGIN - CANVAS_W).abs() < 1e-3);
    }

    #[test]
    fn grid_has_128_big_enough_cells_inside_the_module() {
        let mut cells = Vec::new();
        for track in 0..DRUM_TRACKS {
            for step in 0..DRUM_STEPS {
                let cell = step_cell(track, step);
                assert!(GRID.contains_rect(&cell), "paso {track}/{step}");
                assert!(cell.w >= MIN_HIT_SIZE && cell.h >= MIN_HIT_SIZE);
                cells.push(cell);
            }
            for toggle in [mute_button(track), solo_button(track)] {
                assert!(GRID.contains_rect(&toggle));
                cells.push(toggle);
            }
        }
        assert_eq!(cells.len(), 128 + 16);
        for (i, a) in cells.iter().enumerate() {
            for b in cells.iter().skip(i + 1) {
                assert!(!a.intersects(b), "{a:?} pisa {b:?}");
            }
        }
    }

    #[test]
    fn sequencer_controls_fit() {
        let mut rects: Vec<DesignRect> = (0..5).map(transport_button).collect();
        rects.extend([PATTERN, SEQ_KNOBS]);
        for (i, a) in rects.iter().enumerate() {
            assert!(SEQUENCER.contains_rect(a), "{a:?}");
            for b in rects.iter().skip(i + 1) {
                assert!(!a.intersects(b));
            }
        }
        const { assert!(PATTERN.w / 16.0 - 2.0 >= MIN_HIT_SIZE, "segmentos ≥ 24") };
        assert!(OUTPUT.contains_rect(&VOLUME_CELL) && OUTPUT.contains_rect(&METER));
        assert!(!VOLUME_CELL.intersects(&METER));
    }

    #[test]
    fn instrument_cells_fit_their_column() {
        for track in 0..DRUM_TRACKS {
            let column = instrument_column(track);
            assert!(INSTRUMENTS.contains_rect(&column));
            let cells: Vec<DesignRect> = [0, 1, 2, 3, 100, 101]
                .map(|i| instrument_cell(track, i))
                .to_vec();
            for (i, a) in cells.iter().enumerate() {
                assert!(column.contains_rect(a), "pista {track}, celda {i}");
                for b in cells.iter().skip(i + 1) {
                    assert!(!a.intersects(b));
                }
            }
        }
    }
}
