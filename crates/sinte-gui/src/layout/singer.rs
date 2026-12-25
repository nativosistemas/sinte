//! Rejilla de Sinte Voz (spec 022, FR-2217): toda posición del panel sale de aquí. Mismo margen,
//! separación, título y fila de perillas que Sinte. Los módulos siguen el flujo de señal.
//!
//! ```text
//! HEADER ──────────────────────────────────────────────────────────────
//! LETRA (campo de letra con la sílaba actual · RESET · MOTOR y BANCO, spec 023)
//! FUENTE            │ TRACTO          │ EXPRESIÓN
//! AMP                         │ OUTPUT
//! EFFECTS (CHORUS · DELAY · REVERB)
//! KEYBOARD
//! ```

use super::{DesignRect, GAP, HEADER_H, KNOB_ROW_H, MARGIN, TITLE_H};
use sinte_core::singer::SingerParamId;

/// Ancho del lienzo.
pub const CANVAS_W: f32 = 1_120.0;
/// Alto del lienzo.
pub const CANVAS_H: f32 = 720.0;
/// Alto de un botón o de un control segmentado.
pub const CONTROL_H: f32 = 28.0;

const INNER_W: f32 = CANVAS_W - 2.0 * MARGIN;
const LYRIC_Y: f32 = HEADER_H + GAP;
const LYRIC_H: f32 = 120.0;
const ROW_H: f32 = TITLE_H + KNOB_ROW_H + 16.0;
const ROW1_Y: f32 = LYRIC_Y + LYRIC_H + GAP;
const ROW2_Y: f32 = ROW1_Y + ROW_H + GAP;
const FX_Y: f32 = ROW2_Y + ROW_H + GAP;
const FX_H: f32 = 112.0;
const KEYS_Y: f32 = FX_Y + FX_H + GAP;
const SOURCE_W: f32 = 372.0;
const TRACT_W: f32 = 330.0;
const AMP_W: f32 = 520.0;

/// Cabecera.
pub const HEADER: DesignRect = DesignRect::new(0.0, 0.0, CANVAS_W, HEADER_H);
/// Módulo LETRA.
pub const LYRIC: DesignRect = DesignRect::new(MARGIN, LYRIC_Y, INNER_W, LYRIC_H);
/// Módulo FUENTE (glotis).
pub const SOURCE: DesignRect = DesignRect::new(MARGIN, ROW1_Y, SOURCE_W, ROW_H);
/// Módulo TRACTO (formantes y dialecto).
pub const TRACT: DesignRect = DesignRect::new(MARGIN + SOURCE_W + GAP, ROW1_Y, TRACT_W, ROW_H);
/// Módulo EXPRESIÓN.
pub const EXPRESSION: DesignRect = DesignRect::new(
    TRACT.x + TRACT_W + GAP,
    ROW1_Y,
    CANVAS_W - MARGIN - (TRACT.x + TRACT_W + GAP),
    ROW_H,
);
/// Módulo AMP.
pub const AMP: DesignRect = DesignRect::new(MARGIN, ROW2_Y, AMP_W, ROW_H);
/// Módulo OUTPUT.
pub const OUTPUT: DesignRect =
    DesignRect::new(MARGIN + AMP_W + GAP, ROW2_Y, INNER_W - AMP_W - GAP, ROW_H);
/// Módulo EFFECTS.
pub const EFFECTS: DesignRect = DesignRect::new(MARGIN, FX_Y, INNER_W, FX_H);
/// Teclado en pantalla.
pub const KEYBOARD: DesignRect =
    DesignRect::new(MARGIN, KEYS_Y, INNER_W, CANVAS_H - MARGIN - KEYS_Y);

/// Módulos, en el orden del flujo de señal.
pub const MODULES: [(&str, DesignRect); 9] = [
    ("HEADER", HEADER),
    ("LETRA", LYRIC),
    ("FUENTE", SOURCE),
    ("TRACTO", TRACT),
    ("EXPRESIÓN", EXPRESSION),
    ("AMP", AMP),
    ("OUTPUT", OUTPUT),
    ("EFFECTS", EFFECTS),
    ("KEYBOARD", KEYBOARD),
];

// --- LETRA ---

const LYRIC_TOP: f32 = LYRIC.y + TITLE_H + 4.0;
const RESET_W: f32 = 72.0;
const BANK_W: f32 = 240.0;
const BANK_X: f32 = LYRIC.x + LYRIC.w - MARGIN - BANK_W;
const RESET_X: f32 = BANK_X - MARGIN - RESET_W;
/// Campo de la letra (edición arriba, sílabas abajo).
pub const LYRIC_FIELD: DesignRect = DesignRect::new(
    LYRIC.x + MARGIN,
    LYRIC_TOP,
    RESET_X - MARGIN - (LYRIC.x + MARGIN),
    LYRIC.y + LYRIC.h - MARGIN - LYRIC_TOP,
);
/// Botón RESET (vuelve a la primera sílaba).
pub const RESET_BUTTON: DesignRect = DesignRect::new(RESET_X, LYRIC_TOP, RESET_W, CONTROL_H);
/// Ancla (derecha, arriba) del estado de la letra (sílabas, avisos o error).
pub const LYRIC_STATUS_POS: (f32, f32) = (RESET_X + RESET_W, LYRIC_TOP + CONTROL_H + GAP);
/// Elección del motor (ENGINE: FORMANTES · BANCO, spec 023).
pub const ENGINE_CHOICE: DesignRect = DesignRect::new(BANK_X, LYRIC_TOP, BANK_W, CONTROL_H);
/// Botón BANCO… (elige la carpeta del banco de voz).
pub const BANK_BUTTON: DesignRect =
    DesignRect::new(BANK_X, LYRIC_TOP + CONTROL_H + GAP, BANK_W, CONTROL_H);
/// Ancla (izquierda, arriba) del estado del banco (nombre, esquema o error).
pub const BANK_STATUS_POS: (f32, f32) = (BANK_X, LYRIC_TOP + 2.0 * (CONTROL_H + GAP));

// --- celdas de parámetros ---

const fn knob_y(module: DesignRect) -> f32 {
    module.y + TITLE_H + 4.0
}

fn cell(x: f32, w: f32, y: f32, index: u8, count: u8) -> DesignRect {
    DesignRect::new(x, y, w, KNOB_ROW_H).column(index, count)
}

const fn segmented(x: f32, y: f32, w: f32) -> DesignRect {
    DesignRect::new(x, y + (KNOB_ROW_H - CONTROL_H) / 2.0 - 8.0, w, CONTROL_H)
}

const VOWEL_W: f32 = 190.0;
const DIALECT_W: f32 = 210.0;
const OUT_KNOBS_W: f32 = 168.0;
/// Medidor de salida.
pub const METER: DesignRect = DesignRect::new(
    OUTPUT.x + OUTPUT.w - MARGIN - 60.0,
    OUTPUT.y + TITLE_H + 4.0,
    60.0,
    OUTPUT.h - TITLE_H - 4.0 - MARGIN,
);
const FX_ROW: f32 = EFFECTS.y + EFFECTS.h - KNOB_ROW_H - 4.0;
const CHORUS_W: f32 = 200.0;
const FX_KNOB_W: f32 = 100.0;
const DELAY_X: f32 = EFFECTS.x + MARGIN + CHORUS_W + 2.0 * GAP;
const REVERB_X: f32 = DELAY_X + 3.0 * FX_KNOB_W + 2.0 * GAP;

/// Hueco (diseño) del control de `id`: perilla o control segmentado (VOWEL, DIALECT, CHORUS).
pub fn param_cell(id: SingerParamId) -> DesignRect {
    use SingerParamId as P;
    let src_x = SOURCE.x + GAP;
    let src_knobs_w = SOURCE.w - 3.0 * GAP - VOWEL_W;
    let tr_x = TRACT.x + GAP;
    let ex_x = EXPRESSION.x + GAP;
    let ex_w = EXPRESSION.w - 2.0 * GAP;
    let amp_x = AMP.x + GAP;
    let amp_w = AMP.w - 2.0 * GAP;
    match id {
        P::Engine => ENGINE_CHOICE,
        P::Tension => cell(src_x, src_knobs_w, knob_y(SOURCE), 0, 2),
        P::Breath => cell(src_x, src_knobs_w, knob_y(SOURCE), 1, 2),
        P::Vowel => segmented(src_x + src_knobs_w + GAP, knob_y(SOURCE), VOWEL_W),
        P::Formant => cell(tr_x, TRACT.w - 3.0 * GAP - DIALECT_W, knob_y(TRACT), 0, 1),
        P::Dialect => segmented(
            TRACT.x + TRACT.w - GAP - DIALECT_W,
            knob_y(TRACT),
            DIALECT_W,
        ),
        P::Vibrato => cell(ex_x, ex_w, knob_y(EXPRESSION), 0, 5),
        P::VibRate => cell(ex_x, ex_w, knob_y(EXPRESSION), 1, 5),
        P::VibDelay => cell(ex_x, ex_w, knob_y(EXPRESSION), 2, 5),
        P::Portamento => cell(ex_x, ex_w, knob_y(EXPRESSION), 3, 5),
        P::VelSens => cell(ex_x, ex_w, knob_y(EXPRESSION), 4, 5),
        P::Attack => cell(amp_x, amp_w, knob_y(AMP), 0, 4),
        P::Decay => cell(amp_x, amp_w, knob_y(AMP), 1, 4),
        P::Sustain => cell(amp_x, amp_w, knob_y(AMP), 2, 4),
        P::Release => cell(amp_x, amp_w, knob_y(AMP), 3, 4),
        P::Volume => cell(OUTPUT.x + GAP, OUT_KNOBS_W, knob_y(OUTPUT), 0, 2),
        P::Pan => cell(OUTPUT.x + GAP, OUT_KNOBS_W, knob_y(OUTPUT), 1, 2),
        P::ChorusMode => segmented(EFFECTS.x + MARGIN, FX_ROW, CHORUS_W),
        P::DelayTime => cell(DELAY_X, 3.0 * FX_KNOB_W, FX_ROW, 0, 3),
        P::DelayFeedback => cell(DELAY_X, 3.0 * FX_KNOB_W, FX_ROW, 1, 3),
        P::DelayMix => cell(DELAY_X, 3.0 * FX_KNOB_W, FX_ROW, 2, 3),
        P::ReverbSize => cell(REVERB_X, 3.0 * FX_KNOB_W, FX_ROW, 0, 3),
        P::ReverbDamp => cell(REVERB_X, 3.0 * FX_KNOB_W, FX_ROW, 1, 3),
        P::ReverbMix => cell(REVERB_X, 3.0 * FX_KNOB_W, FX_ROW, 2, 3),
    }
}

/// Módulo al que pertenece el control de `id`.
pub const fn module_of(id: SingerParamId) -> DesignRect {
    use SingerParamId as P;
    match id {
        P::Engine => LYRIC,
        P::Tension | P::Breath | P::Vowel => SOURCE,
        P::Formant | P::Dialect => TRACT,
        P::Vibrato | P::VibRate | P::VibDelay | P::Portamento | P::VelSens => EXPRESSION,
        P::Attack | P::Decay | P::Sustain | P::Release => AMP,
        P::Volume | P::Pan => OUTPUT,
        P::ChorusMode
        | P::DelayTime
        | P::DelayFeedback
        | P::DelayMix
        | P::ReverbSize
        | P::ReverbDamp
        | P::ReverbMix => EFFECTS,
    }
}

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
        assert!((KEYBOARD.bottom() + MARGIN - CANVAS_H).abs() < 1e-3);
        assert!((EXPRESSION.right() + MARGIN - CANVAS_W).abs() < 1e-3);
        assert!((OUTPUT.right() + MARGIN - CANVAS_W).abs() < 1e-3);
        const { assert!(KEYBOARD.h >= 100.0) };
    }

    #[test]
    fn every_parameter_has_its_own_cell_inside_its_module() {
        let cells: Vec<_> = SingerParamId::ALL.map(|id| (id, param_cell(id))).to_vec();
        for (i, (id, rect)) in cells.iter().enumerate() {
            assert!(
                module_of(*id).contains_rect(rect),
                "{id:?} se sale de su módulo"
            );
            assert!(rect.w >= MIN_HIT_SIZE && rect.h >= MIN_HIT_SIZE, "{id:?}");
            for (other, other_rect) in cells.iter().skip(i + 1) {
                assert!(
                    !rect.inset(0.01).intersects(other_rect),
                    "{id:?} pisa {other:?}"
                );
            }
            assert!(!rect.intersects(&METER), "{id:?} pisa el medidor");
        }
    }

    #[test]
    fn lyric_parts_fit() {
        assert!(LYRIC.contains_rect(&LYRIC_FIELD));
        assert!(LYRIC.contains_rect(&RESET_BUTTON));
        assert!(!LYRIC_FIELD.intersects(&RESET_BUTTON));
        for rect in [ENGINE_CHOICE, BANK_BUTTON] {
            assert!(LYRIC.contains_rect(&rect));
            assert!(!rect.intersects(&RESET_BUTTON) && !rect.intersects(&LYRIC_FIELD));
        }
        assert!(BANK_STATUS_POS.1 + 12.0 <= LYRIC.bottom());
        const { assert!(LYRIC_FIELD.h >= 60.0) };
        assert!(OUTPUT.contains_rect(&METER));
    }
}
