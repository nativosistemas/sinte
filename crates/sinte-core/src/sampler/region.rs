//! Región de reproducción y bucle (`SampleRegion`), en frames del sample.
//!
//! En la Fase 3 (MVP) solo existe la región completa; las correcciones de START, END y del
//! bucle (data-model, «Región de reproducción») llegan con la Historia 4.

/// Región de reproducción en frames del sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRegion {
    /// Primer frame que suena.
    pub start: u32,
    /// Frame donde termina (exclusivo).
    pub end: u32,
}

impl SampleRegion {
    /// Todo el sample.
    pub const fn whole(frames: u32) -> Self {
        Self {
            start: 0,
            end: frames,
        }
    }
}
