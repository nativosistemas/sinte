//! Módulos del panel, en el orden del flujo de señal (spec 007, FR-601):
//! OSCILLATOR → FILTER → OUTPUT en la primera fila; sus moduladores (LFO, FILTER ENV,
//! AMP ENV) debajo de cada uno; después los efectos y el teclado.
//!
//! Cada módulo deriva sus zonas de su rectángulo en [`crate::layout`] y expone
//! `hit_rects()` con las zonas interactivas, que un test común comprueba (sin solapes,
//! dentro del módulo y con tamaño mínimo).

pub mod effects;
pub mod envelope;
pub mod filter;
pub mod header;
pub mod lfo;
pub mod oscillator;
pub mod output;

use crate::layout::{DesignRect, Layout};
use crate::widgets::knob::{self, Knob};
use egui::{Color32, Ui};
use sinte_core::{ParamId, ParamStore};

/// Zona interactiva con nombre (para los tests de la rejilla).
pub type Hit = (&'static str, DesignRect);

/// Celda de la perilla `index` de una fila de `count`.
fn knob_cell(row: DesignRect, index: usize, count: usize) -> DesignRect {
    let narrow = |n: usize| u8::try_from(n).unwrap_or(u8::MAX);
    row.column(narrow(index), narrow(count))
}

/// Dibuja una fila de perillas repartidas por igual en `row`.
pub fn show_knobs(
    ui: &Ui,
    layout: &Layout,
    store: &ParamStore,
    row: DesignRect,
    knobs: &[Knob],
    accent: Color32,
) {
    for (index, knob) in knobs.iter().enumerate() {
        knob.show(
            ui,
            layout,
            store,
            knob_cell(row, index, knobs.len()),
            accent,
        );
    }
}

/// Zonas interactivas de una fila de perillas.
pub fn knob_hits(row: DesignRect, knobs: &[Knob]) -> Vec<Hit> {
    knobs
        .iter()
        .enumerate()
        .map(|(index, k)| {
            (
                k.param.spec().name,
                knob::hit_rect(knob_cell(row, index, knobs.len())),
            )
        })
        .collect()
}

/// Escribe en el store el índice elegido en un control segmentado.
pub fn set_choice(store: &ParamStore, param: ParamId, index: u8) {
    // Índice siempre válido: el store solo rechaza valores no finitos.
    let _ = store.set(param, f32::from(index));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{
        AMP_ENV, CHORUS, DELAY, FILTER, FILTER_ENV, HEADER, KEYBOARD, LFO, MIN_HIT_SIZE, OSC,
        OUTPUT, REVERB,
    };
    use crate::{pad, preset_bar};

    /// Todas las zonas interactivas del panel, agrupadas por su módulo.
    fn all_hits() -> Vec<(DesignRect, Vec<Hit>)> {
        vec![
            (HEADER, preset_bar::hit_rects()),
            (OSC, oscillator::hit_rects()),
            (FILTER, filter::hit_rects()),
            (OUTPUT, output::hit_rects()),
            (LFO, lfo::hit_rects()),
            (FILTER_ENV, envelope::FILTER.hit_rects()),
            (AMP_ENV, envelope::AMP.hit_rects()),
            (CHORUS, effects::chorus_hit_rects()),
            (DELAY, effects::DELAY_FX.hit_rects()),
            (REVERB, effects::REVERB_FX.hit_rects()),
            (KEYBOARD, pad::hit_rects()),
        ]
    }

    #[test]
    fn every_control_sits_inside_its_module_and_is_big_enough() {
        for (module, hits) in all_hits() {
            assert_ne!(hits.len(), 0, "todo módulo tiene controles");
            for (name, rect) in hits {
                assert!(module.contains_rect(&rect), "{name} se sale de su módulo");
                assert!(
                    rect.w >= MIN_HIT_SIZE && rect.h >= MIN_HIT_SIZE,
                    "{name}: zona interactiva demasiado pequeña"
                );
            }
        }
    }

    #[test]
    fn no_two_controls_overlap() {
        let hits: Vec<Hit> = all_hits().into_iter().flat_map(|(_, h)| h).collect();
        for (i, (name, rect)) in hits.iter().enumerate() {
            for (other_name, other) in hits.iter().skip(i + 1) {
                assert!(!rect.intersects(other), "{name} pisa {other_name}");
            }
        }
    }

    #[test]
    fn every_parameter_has_exactly_one_control() {
        let names: Vec<&str> = all_hits()
            .into_iter()
            .flat_map(|(_, h)| h)
            .map(|(name, _)| name)
            .collect();
        for id in ParamId::ALL {
            let count = names.iter().filter(|n| **n == id.spec().name).count();
            assert_eq!(count, 1, "{:?} ({})", id, id.spec().name);
        }
    }
}
