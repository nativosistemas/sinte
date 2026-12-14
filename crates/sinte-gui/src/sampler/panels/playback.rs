//! Módulo PLAYBACK: ROOT, TRANSPOSE, FINE, MODE (ONE-SHOT · LOOP), START, END, LOOP START,
//! LOOP END y CROSSFADE. CROSSFADE muestra el valor **efectivo** (research R6): con LOOP START
//! pegado a START o un loop corto, el crossfade que suena es menor que el elegido.

use super::{Hit, SamplerKnob, SamplerStore, choice_hit, knob_hits, show_choice, show_knobs};
use crate::layout::Layout;
use crate::layout::sampler::{PLAYBACK, param_cell};
use crate::theme::ACCENT_OSC;
use crate::widgets::frame;
use egui::Ui;
use sinte_core::sampler::region::SampleRegion;
use sinte_core::sampler::{PlayMode, PlaybackParams, SamplerParamId as P};

/// Perillas del módulo, salvo CROSSFADE (que muestra su valor efectivo).
pub const KNOBS: [SamplerKnob; 7] = [
    SamplerKnob::new(P::Root, "ROOT"),
    SamplerKnob::new(P::Transpose, "TRANSPOSE"),
    SamplerKnob::new(P::Fine, "FINE"),
    SamplerKnob::new(P::Start, "START"),
    SamplerKnob::new(P::End, "END"),
    SamplerKnob::new(P::LoopStart, "LOOP START"),
    SamplerKnob::new(P::LoopEnd, "LOOP END"),
];

/// Perilla CROSSFADE.
pub const CROSSFADE: SamplerKnob = SamplerKnob::new(P::Crossfade, "XFADE");

/// Nombres de los modos, en orden de índice.
pub const MODE_NAMES: [&str; 2] = [PlayMode::OneShot.label(), PlayMode::Loop.label()];

/// Texto del crossfade efectivo sobre un sample de `frames` frames («8 %»).
pub fn crossfade_text(playback: &PlaybackParams, frames: u32) -> String {
    let fraction = SampleRegion::new(playback, frames).crossfade_fraction();
    format!("{:.0} %", fraction * 100.0)
}

/// Dibuja el módulo y procesa sus controles. `playback` son los valores actuales y `frames`
/// la longitud del sample que suena, si hay (para el crossfade efectivo).
pub fn show(
    ui: &Ui,
    layout: &Layout,
    store: &SamplerStore,
    playback: &PlaybackParams,
    frames: Option<u32>,
) {
    frame::module(ui.painter(), layout, PLAYBACK, Some("PLAYBACK"), ACCENT_OSC);
    show_choice(ui, layout, store, P::Mode, &MODE_NAMES, ACCENT_OSC);
    show_knobs(ui, layout, store, &KNOBS, ACCENT_OSC);
    let text = frames.map(|f| crossfade_text(playback, f));
    CROSSFADE.show_with_text(
        ui,
        layout,
        store,
        param_cell(P::Crossfade),
        ACCENT_OSC,
        text,
    );
}

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    let mut hits = vec![choice_hit(P::Mode)];
    hits.extend(knob_hits(&KNOBS));
    hits.extend(knob_hits(&[CROSSFADE]));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::sampler::SamplerParams;

    #[test]
    fn mode_names_follow_the_parameter_order() {
        for (name, mode) in MODE_NAMES.iter().zip(PlayMode::ALL) {
            assert_eq!(*name, mode.label());
        }
    }

    #[test]
    fn crossfade_shows_the_effective_value() {
        let mut p = SamplerParams::default().playback;
        p.loop_start = 0.5;
        p.loop_end = 0.9;
        p.crossfade = 0.1;
        assert_eq!(crossfade_text(&p, 1_000), "10 %");
        // Sin margen antes del loop: no hay crossfade.
        p.loop_start = 0.0;
        assert_eq!(crossfade_text(&p, 1_000), "0 %");
    }
}
