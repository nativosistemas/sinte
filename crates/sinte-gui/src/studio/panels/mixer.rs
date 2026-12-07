//! Módulo MIXER (FR-1040, FR-1041): VOLUME, PAN y medidor de cada pista, y MASTER.

use super::{kind_accent, track_name};
use crate::layout::studio::{MIXER, strip, strip_meter, strip_pan, strip_volume};
use crate::layout::{DesignRect, Layout};
use crate::panels::Hit;
use crate::theme::{ACCENT_AMP, FONT_LABEL, TEXT, TEXT_DIM};
use crate::widgets::knob::{self, Knob};
use crate::widgets::meter::{MeterBallistics, paint_bar};
use crate::widgets::{frame, paint};
use egui::{Align2, Ui};
use sinte_core::constants::STUDIO_MAX_TRACKS;
use sinte_core::studio::{StudioParamId, StudioShared, TrackIndex};

/// Tira del MASTER.
const MASTER_STRIP: usize = STUDIO_MAX_TRACKS;

/// Zonas interactivas del módulo (VOLUME y PAN por pista, MASTER).
pub fn hit_rects() -> Vec<Hit> {
    let mut hits: Vec<Hit> = TrackIndex::all()
        .flat_map(|t| {
            [
                (
                    StudioParamId::volume(t).key(),
                    knob::hit_rect(strip_volume(t.get())),
                ),
                (
                    StudioParamId::pan(t).key(),
                    knob::hit_rect(strip_pan(t.get())),
                ),
            ]
        })
        .collect();
    hits.push((
        StudioParamId::MASTER_VOLUME.key(),
        knob::hit_rect(strip_volume(MASTER_STRIP)),
    ));
    hits
}

fn paint_meter(ui: &Ui, layout: &Layout, rect: DesignRect, levels: [f32; 2]) {
    let half = rect.w / 2.0 - 1.0;
    let left = DesignRect::new(rect.x, rect.y, half, rect.h);
    let right = DesignRect::new(rect.right() - half, rect.y, half, rect.h);
    paint_bar(ui.painter(), layout, left, levels[0]);
    paint_bar(ui.painter(), layout, right, levels[1]);
}

fn label(ui: &Ui, layout: &Layout, index: usize, text: &str, used: bool) {
    let s = strip(index);
    paint::text(
        ui.painter(),
        layout,
        (s.x + 8.0, s.y + 8.0),
        Align2::LEFT_CENTER,
        text,
        FONT_LABEL,
        if used { TEXT } else { TEXT_DIM },
    );
}

/// Dibuja el mezclador. `meters` tiene una entrada por pista y la última es la del MASTER.
pub fn show(
    ui: &Ui,
    layout: &Layout,
    shared: &StudioShared,
    meters: &[MeterBallistics; STUDIO_MAX_TRACKS + 1],
) {
    frame::module(ui.painter(), layout, MIXER, Some("MIXER"), ACCENT_AMP);
    for (track, meter) in TrackIndex::all().zip(meters) {
        let index = track.get();
        let Some(kind) = shared.slot(track).kind() else {
            label(ui, layout, index, "—", false);
            continue;
        };
        label(ui, layout, index, &track_name(track, kind), true);
        let accent = kind_accent(kind);
        Knob::new(StudioParamId::volume(track), "VOLUME").show(
            ui,
            layout,
            &shared.params,
            strip_volume(index),
            accent,
        );
        Knob::new(StudioParamId::pan(track), "PAN").show(
            ui,
            layout,
            &shared.params,
            strip_pan(index),
            accent,
        );
        paint_meter(ui, layout, strip_meter(index), meter.levels());
    }
    label(ui, layout, MASTER_STRIP, "MASTER", true);
    Knob::new(StudioParamId::MASTER_VOLUME, "VOLUME").show(
        ui,
        layout,
        &shared.params,
        strip_volume(MASTER_STRIP),
        ACCENT_AMP,
    );
    if let Some(master) = meters.last() {
        paint_meter(ui, layout, strip_meter(MASTER_STRIP), master.levels());
    }
}
