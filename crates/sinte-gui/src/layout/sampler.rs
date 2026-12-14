//! Rejilla del sampler (spec 014, FR-1450): toda posición del panel de Sinte Sampler sale de
//! aquí. Mismo margen, separación, título y fila de perillas que Sinte. Los huecos de los 32
//! parámetros están reservados desde el principio ([`param_cell`]).
//!
//! ```text
//! HEADER ──────────────────────────────────────────────────────────────
//! SAMPLE (LOAD, nombre, información, forma de onda)  │ PLAYBACK
//! AMP                │ FILTER                         │ OUTPUT
//! EFFECTS (CHORUS · DELAY · REVERB)
//! KEYBOARD
//! ```

use super::{DesignRect, GAP, HEADER_H, KNOB_ROW_H, MARGIN, TITLE_H};
use sinte_core::sampler::SamplerParamId;

/// Ancho del lienzo del sampler.
pub const CANVAS_W: f32 = 1_120.0;
/// Alto del lienzo del sampler.
pub const CANVAS_H: f32 = 720.0;

/// Alto de un botón o de un control segmentado.
pub const CONTROL_H: f32 = 28.0;

const INNER_W: f32 = CANVAS_W - 2.0 * MARGIN;
const ROW1_Y: f32 = HEADER_H + GAP;
const ROW1_H: f32 = 200.0;
const ROW2_Y: f32 = ROW1_Y + ROW1_H + GAP;
const ROW2_H: f32 = 200.0;
const FX_Y: f32 = ROW2_Y + ROW2_H + GAP;
const FX_H: f32 = 112.0;
const KEYS_Y: f32 = FX_Y + FX_H + GAP;
const SAMPLE_W: f32 = 620.0;
const AMP_W: f32 = 300.0;
const FILTER_W: f32 = 500.0;

/// Cabecera.
pub const HEADER: DesignRect = DesignRect::new(0.0, 0.0, CANVAS_W, HEADER_H);
/// Módulo SAMPLE.
pub const SAMPLE: DesignRect = DesignRect::new(MARGIN, ROW1_Y, SAMPLE_W, ROW1_H);
/// Módulo PLAYBACK.
pub const PLAYBACK: DesignRect = DesignRect::new(
    MARGIN + SAMPLE_W + GAP,
    ROW1_Y,
    INNER_W - SAMPLE_W - GAP,
    ROW1_H,
);
/// Módulo AMP.
pub const AMP: DesignRect = DesignRect::new(MARGIN, ROW2_Y, AMP_W, ROW2_H);
/// Módulo FILTER.
pub const FILTER: DesignRect = DesignRect::new(MARGIN + AMP_W + GAP, ROW2_Y, FILTER_W, ROW2_H);
/// Módulo OUTPUT.
pub const OUTPUT: DesignRect = DesignRect::new(
    FILTER.x + FILTER_W + GAP,
    ROW2_Y,
    CANVAS_W - MARGIN - (FILTER.x + FILTER_W + GAP),
    ROW2_H,
);
/// Módulo EFFECTS.
pub const EFFECTS: DesignRect = DesignRect::new(MARGIN, FX_Y, INNER_W, FX_H);
/// Teclado en pantalla.
pub const KEYBOARD: DesignRect =
    DesignRect::new(MARGIN, KEYS_Y, INNER_W, CANVAS_H - MARGIN - KEYS_Y);

/// Módulos, en el orden del flujo de señal.
pub const MODULES: [(&str, DesignRect); 8] = [
    ("HEADER", HEADER),
    ("SAMPLE", SAMPLE),
    ("PLAYBACK", PLAYBACK),
    ("AMP", AMP),
    ("FILTER", FILTER),
    ("OUTPUT", OUTPUT),
    ("EFFECTS", EFFECTS),
    ("KEYBOARD", KEYBOARD),
];

// --- SAMPLE ---

const SAMPLE_TOP: f32 = SAMPLE.y + TITLE_H + 4.0;
/// Botón LOAD.
pub const LOAD_BUTTON: DesignRect = DesignRect::new(SAMPLE.x + MARGIN, SAMPLE_TOP, 80.0, CONTROL_H);
/// Ancla (izquierda, centro) del nombre del sample.
pub const NAME_POS: (f32, f32) = (
    LOAD_BUTTON.x + LOAD_BUTTON.w + MARGIN,
    SAMPLE_TOP + CONTROL_H / 2.0,
);
/// Ancla (derecha, centro) de la información (duración, canales, frecuencia).
pub const INFO_POS: (f32, f32) = (SAMPLE.x + SAMPLE.w - MARGIN, SAMPLE_TOP + CONTROL_H / 2.0);
/// Vista de la forma de onda.
pub const WAVE: DesignRect = DesignRect::new(
    SAMPLE.x + MARGIN,
    SAMPLE_TOP + CONTROL_H + GAP,
    SAMPLE.w - 2.0 * MARGIN,
    SAMPLE.y + SAMPLE.h - MARGIN - (SAMPLE_TOP + CONTROL_H + GAP),
);

// --- celdas de parámetros ---

/// Fila superior de perillas de un módulo de 200 de alto.
const fn top_row(module: DesignRect) -> f32 {
    module.y + TITLE_H + 4.0
}

/// Fila inferior de perillas de un módulo.
const fn bottom_row(module: DesignRect) -> f32 {
    module.y + module.h - KNOB_ROW_H - 4.0
}

/// Celda `index` de `count` en la franja `[x, x + w)` a la altura `y`.
fn cell(x: f32, w: f32, y: f32, index: u8, count: u8) -> DesignRect {
    DesignRect::new(x, y, w, KNOB_ROW_H).column(index, count)
}

/// Control segmentado centrado verticalmente en una fila de perillas.
const fn segmented(x: f32, y: f32, w: f32) -> DesignRect {
    DesignRect::new(x, y + (KNOB_ROW_H - CONTROL_H) / 2.0 - 8.0, w, CONTROL_H)
}

const PB_X: f32 = PLAYBACK.x + GAP;
const PB_W: f32 = PLAYBACK.w - 2.0 * GAP;
const MODE_W: f32 = 170.0;
const FILTER_TYPE_W: f32 = 120.0;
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

/// Hueco (diseño) del control de `id`: perilla o control segmentado (MODE, TYPE, CHORUS).
pub fn param_cell(id: SamplerParamId) -> DesignRect {
    use SamplerParamId as P;
    let pb_knobs_w = PB_W - MODE_W - GAP;
    let amp_x = AMP.x + GAP;
    let amp_w = AMP.w - 2.0 * GAP;
    let flt_x = FILTER.x + GAP;
    let flt_w = FILTER.w - 2.0 * GAP;
    let flt_knobs_x = flt_x + FILTER_TYPE_W + GAP;
    let flt_knobs_w = flt_w - FILTER_TYPE_W - GAP;
    match id {
        P::Root => cell(PB_X, pb_knobs_w, top_row(PLAYBACK), 0, 3),
        P::Transpose => cell(PB_X, pb_knobs_w, top_row(PLAYBACK), 1, 3),
        P::Fine => cell(PB_X, pb_knobs_w, top_row(PLAYBACK), 2, 3),
        P::Mode => segmented(PB_X + pb_knobs_w + GAP, top_row(PLAYBACK), MODE_W),
        P::Start => cell(PB_X, PB_W, bottom_row(PLAYBACK), 0, 5),
        P::End => cell(PB_X, PB_W, bottom_row(PLAYBACK), 1, 5),
        P::LoopStart => cell(PB_X, PB_W, bottom_row(PLAYBACK), 2, 5),
        P::LoopEnd => cell(PB_X, PB_W, bottom_row(PLAYBACK), 3, 5),
        P::Crossfade => cell(PB_X, PB_W, bottom_row(PLAYBACK), 4, 5),
        P::Attack => cell(amp_x, amp_w, top_row(AMP), 0, 4),
        P::Decay => cell(amp_x, amp_w, top_row(AMP), 1, 4),
        P::Sustain => cell(amp_x, amp_w, top_row(AMP), 2, 4),
        P::Release => cell(amp_x, amp_w, top_row(AMP), 3, 4),
        P::Velocity => cell(amp_x, amp_w, bottom_row(AMP), 0, 4),
        P::FilterType => segmented(flt_x, top_row(FILTER), FILTER_TYPE_W),
        P::Cutoff => cell(flt_knobs_x, flt_knobs_w, top_row(FILTER), 0, 4),
        P::Resonance => cell(flt_knobs_x, flt_knobs_w, top_row(FILTER), 1, 4),
        P::FilterEnvAmount => cell(flt_knobs_x, flt_knobs_w, top_row(FILTER), 2, 4),
        P::KeyTrack => cell(flt_knobs_x, flt_knobs_w, top_row(FILTER), 3, 4),
        P::FilterAttack => cell(flt_x, flt_w, bottom_row(FILTER), 0, 4),
        P::FilterDecay => cell(flt_x, flt_w, bottom_row(FILTER), 1, 4),
        P::FilterSustain => cell(flt_x, flt_w, bottom_row(FILTER), 2, 4),
        P::FilterRelease => cell(flt_x, flt_w, bottom_row(FILTER), 3, 4),
        P::Volume => cell(OUTPUT.x + GAP, OUT_KNOBS_W, top_row(OUTPUT), 0, 2),
        P::Pan => cell(OUTPUT.x + GAP, OUT_KNOBS_W, top_row(OUTPUT), 1, 2),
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
pub const fn module_of(id: SamplerParamId) -> DesignRect {
    use SamplerParamId as P;
    match id {
        P::Root
        | P::Transpose
        | P::Fine
        | P::Start
        | P::End
        | P::Mode
        | P::LoopStart
        | P::LoopEnd
        | P::Crossfade => PLAYBACK,
        P::Attack | P::Decay | P::Sustain | P::Release | P::Velocity => AMP,
        P::FilterType
        | P::Cutoff
        | P::Resonance
        | P::FilterEnvAmount
        | P::KeyTrack
        | P::FilterAttack
        | P::FilterDecay
        | P::FilterSustain
        | P::FilterRelease => FILTER,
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
        assert!((PLAYBACK.right() + MARGIN - CANVAS_W).abs() < 1e-3);
        assert!((OUTPUT.right() + MARGIN - CANVAS_W).abs() < 1e-3);
    }

    #[test]
    fn every_parameter_has_its_own_cell_inside_its_module() {
        let cells: Vec<_> = SamplerParamId::ALL.map(|id| (id, param_cell(id))).to_vec();
        assert_eq!(cells.len(), 32);
        for (i, (id, rect)) in cells.iter().enumerate() {
            assert!(
                module_of(*id).contains_rect(rect),
                "{id:?} se sale de su módulo"
            );
            assert!(rect.w >= MIN_HIT_SIZE && rect.h >= MIN_HIT_SIZE, "{id:?}");
            // Las celdas contiguas se tocan: se comparan con un margen de redondeo.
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
    fn sample_module_parts_fit() {
        for part in [LOAD_BUTTON, WAVE] {
            assert!(SAMPLE.contains_rect(&part), "{part:?}");
        }
        assert!(!LOAD_BUTTON.intersects(&WAVE));
        const { assert!(WAVE.h >= 100.0) };
        assert!(OUTPUT.contains_rect(&METER));
    }
}
