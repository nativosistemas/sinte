//! Módulos del estudio: TRANSPORT, ARRANGE (pistas + línea de tiempo) y MIXER. Cada uno deriva sus
//! zonas de [`crate::layout::studio`] y expone `hit_rects()` para el test común de la rejilla.

pub mod mixer;
pub mod tracks;
pub mod transport;

use crate::theme::{ACCENT_FILTER, ACCENT_FX, ACCENT_LFO, ACCENT_OSC};
use egui::Color32;
use sinte_core::studio::{TrackIndex, TrackKind};

/// Acento de un tipo de pista (los de las marcas de cada instrumento).
pub const fn kind_accent(kind: TrackKind) -> Color32 {
    match kind {
        TrackKind::Sinte => ACCENT_OSC,
        TrackKind::Drums => ACCENT_FILTER,
        TrackKind::Sampler => ACCENT_LFO,
        TrackKind::Singer => ACCENT_FX,
    }
}

/// Nombre visible de una pista: tipo y posición («SINTE 1»).
pub fn track_name(track: TrackIndex, kind: TrackKind) -> String {
    format!("{} {}", kind.label(), track.number())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_kind_and_position() {
        let t = TrackIndex::new(1).unwrap();
        assert_eq!(track_name(t, TrackKind::Drums), "DRUMS 2");
        assert_ne!(kind_accent(TrackKind::Sinte), kind_accent(TrackKind::Drums));
        assert_ne!(
            kind_accent(TrackKind::Sampler),
            kind_accent(TrackKind::Drums)
        );
        assert_eq!(track_name(t, TrackKind::Sampler), "SAMPLER 2");
    }
}
