//! Módulos del panel de Sinte Voz, en el orden del flujo de señal (FR-2217). Cada módulo expone
//! sus zonas para los tests comunes de la rejilla. Las posiciones salen de
//! [`crate::layout::singer::param_cell`]; los controles son los widgets genéricos de Sinte.

use crate::layout::Layout;
use crate::layout::singer::{AMP, EFFECTS, EXPRESSION, METER, OUTPUT, SOURCE, TRACT, param_cell};
use crate::panels::effects::CHORUS_NAMES;
use crate::panels::output::paint_meter;
use crate::theme::{ACCENT_AMP, ACCENT_FILTER, ACCENT_FX, ACCENT_LFO, ACCENT_OSC};
use crate::widgets::frame;
use crate::widgets::knob::{self, Knob};
use crate::widgets::segmented::Segmented;
use egui::{Color32, Ui};
use sinte_core::ParamStoreOf;
use sinte_core::singer::SingerParamId as P;

pub use crate::panels::Hit;

/// Almacén de parámetros de la voz.
pub type SingerStore = ParamStoreOf<P>;
/// Perilla de la voz.
pub type SingerKnob = Knob<P>;

/// Opciones de VOWEL.
pub const VOWEL_NAMES: [&str; 5] = ["A", "E", "I", "O", "U"];
/// Opciones de DIALECT.
pub const DIALECT_NAMES: [&str; 2] = ["NEUTRO", "RIOPLATENSE"];
/// Opciones de ENGINE (spec 023).
pub const ENGINE_NAMES: [&str; 2] = ["FORMANTES", "BANCO"];

/// Perillas de FUENTE.
pub const SOURCE_KNOBS: [SingerKnob; 2] = [
    SingerKnob::new(P::Tension, "TENSION"),
    SingerKnob::new(P::Breath, "BREATH"),
];
/// Perillas de TRACTO.
pub const TRACT_KNOBS: [SingerKnob; 1] = [SingerKnob::new(P::Formant, "FORMANT")];
/// Perillas de EXPRESIÓN.
pub const EXPRESSION_KNOBS: [SingerKnob; 5] = [
    SingerKnob::new(P::Vibrato, "VIBRATO"),
    SingerKnob::new(P::VibRate, "VIB RATE"),
    SingerKnob::new(P::VibDelay, "VIB DELAY"),
    SingerKnob::new(P::Portamento, "PORTAMENTO"),
    SingerKnob::new(P::VelSens, "VEL SENS"),
];
/// Perillas de AMP.
pub const AMP_KNOBS: [SingerKnob; 4] = [
    SingerKnob::new(P::Attack, "ATTACK"),
    SingerKnob::new(P::Decay, "DECAY"),
    SingerKnob::new(P::Sustain, "SUSTAIN"),
    SingerKnob::new(P::Release, "RELEASE"),
];
/// Perillas de OUTPUT.
pub const OUTPUT_KNOBS: [SingerKnob; 2] = [
    SingerKnob::new(P::Volume, "VOLUME"),
    SingerKnob::new(P::Pan, "PAN"),
];
/// Perillas de EFFECTS.
pub const EFFECT_KNOBS: [SingerKnob; 6] = [
    SingerKnob::new(P::DelayTime, "TIME"),
    SingerKnob::new(P::DelayFeedback, "FEEDBACK"),
    SingerKnob::new(P::DelayMix, "MIX"),
    SingerKnob::new(P::ReverbSize, "SIZE"),
    SingerKnob::new(P::ReverbDamp, "DAMP"),
    SingerKnob::new(P::ReverbMix, "MIX"),
];

fn show_knobs(
    ui: &Ui,
    layout: &Layout,
    store: &SingerStore,
    knobs: &[SingerKnob],
    accent: Color32,
) {
    for k in knobs {
        k.show(ui, layout, store, param_cell(k.param), accent);
    }
}

fn knob_hits(knobs: &[SingerKnob]) -> Vec<Hit> {
    knobs
        .iter()
        .map(|k| (k.param.key(), knob::hit_rect(param_cell(k.param))))
        .collect()
}

fn show_choice(
    ui: &Ui,
    layout: &Layout,
    store: &SingerStore,
    param: P,
    options: &[&'static str],
    accent: Color32,
) {
    let selector = Segmented {
        id: param.key(),
        rect: param_cell(param),
        options,
        accent,
    };
    let value = store.get(param);
    let selected = (0..=u8::MAX)
        .take(options.len())
        .find(|i| (f32::from(*i) - value).abs() < 0.5)
        .unwrap_or(0);
    if let Some(index) = selector.show(ui, layout, selected) {
        let _ = store.set(param, f32::from(index));
    }
}

fn choice_hit(param: P) -> Hit {
    (param.key(), param_cell(param))
}

/// Dibuja la elección ENGINE (en el módulo LETRA).
pub fn show_engine(ui: &Ui, layout: &Layout, store: &SingerStore) {
    show_choice(ui, layout, store, P::Engine, &ENGINE_NAMES, ACCENT_FX);
}

/// Zona de ENGINE.
pub fn engine_hit() -> Hit {
    choice_hit(P::Engine)
}

/// Dibuja FUENTE, TRACTO, EXPRESIÓN, AMP, OUTPUT y EFFECTS. `levels` son los niveles `(L, R)`.
pub fn show_all(ui: &Ui, layout: &Layout, store: &SingerStore, levels: [f32; 2]) {
    let painter = ui.painter();
    frame::module(painter, layout, SOURCE, Some("FUENTE"), ACCENT_OSC);
    show_knobs(ui, layout, store, &SOURCE_KNOBS, ACCENT_OSC);
    show_choice(ui, layout, store, P::Vowel, &VOWEL_NAMES, ACCENT_OSC);
    frame::module(painter, layout, TRACT, Some("TRACTO"), ACCENT_FILTER);
    show_knobs(ui, layout, store, &TRACT_KNOBS, ACCENT_FILTER);
    show_choice(ui, layout, store, P::Dialect, &DIALECT_NAMES, ACCENT_FILTER);
    frame::module(painter, layout, EXPRESSION, Some("EXPRESIÓN"), ACCENT_LFO);
    show_knobs(ui, layout, store, &EXPRESSION_KNOBS, ACCENT_LFO);
    frame::module(painter, layout, AMP, Some("AMP"), ACCENT_AMP);
    show_knobs(ui, layout, store, &AMP_KNOBS, ACCENT_AMP);
    frame::module(painter, layout, OUTPUT, Some("OUTPUT"), ACCENT_AMP);
    show_knobs(ui, layout, store, &OUTPUT_KNOBS, ACCENT_AMP);
    paint_meter(painter, layout, METER, levels);
    frame::module(painter, layout, EFFECTS, Some("EFFECTS"), ACCENT_FX);
    show_choice(ui, layout, store, P::ChorusMode, &CHORUS_NAMES, ACCENT_FX);
    show_knobs(ui, layout, store, &EFFECT_KNOBS, ACCENT_FX);
}

/// Zonas interactivas de los módulos de parámetros, con su módulo.
pub fn hit_rects() -> Vec<(crate::layout::DesignRect, Vec<Hit>)> {
    let with = |knobs: &[SingerKnob], choices: &[P]| {
        let mut hits = knob_hits(knobs);
        hits.extend(choices.iter().map(|c| choice_hit(*c)));
        hits
    };
    vec![
        (SOURCE, with(&SOURCE_KNOBS, &[P::Vowel])),
        (TRACT, with(&TRACT_KNOBS, &[P::Dialect])),
        (EXPRESSION, with(&EXPRESSION_KNOBS, &[])),
        (AMP, with(&AMP_KNOBS, &[])),
        (OUTPUT, with(&OUTPUT_KNOBS, &[])),
        (EFFECTS, with(&EFFECT_KNOBS, &[P::ChorusMode])),
    ]
}
