//! Banco de patrones compartido entre la GUI y el hilo de audio (research R6).
//!
//! Una palabra atómica por (patrón, pista): 16 pasos × 2 bits. La GUI escribe y el audio lee la
//! fila entera al disparar cada paso, así que una pista nunca se lee a medias.

use super::track::{PatternIndex, Step, StepIndex, Track};
use crate::constants::{DRUM_PATTERNS, DRUM_STEPS, DRUM_TRACKS};
use std::sync::atomic::{AtomicU32, Ordering};

/// Bits por paso.
const STEP_BITS: usize = 2;

/// Filas de un patrón (una por pista), con 2 bits por paso.
pub type PatternRows = [u32; DRUM_TRACKS];

/// 16 patrones × 8 pistas × 16 pasos en atómicos (`Relaxed`).
#[derive(Debug)]
pub struct PatternBank {
    rows: [AtomicU32; DRUM_PATTERNS * DRUM_TRACKS],
}

impl Default for PatternBank {
    fn default() -> Self {
        Self::new()
    }
}

/// Desplazamiento del paso `step` dentro de su fila.
fn shift(step: StepIndex) -> usize {
    step.get() * STEP_BITS
}

/// Paso `step` de una fila.
pub fn step_in_row(row: u32, step: StepIndex) -> Step {
    Step::from_bits(row >> shift(step))
}

/// Fila con el paso `step` cambiado a `value`.
pub fn with_step(row: u32, step: StepIndex, value: Step) -> u32 {
    let mask = 0b11 << shift(step);
    (row & !mask) | (value.bits() << shift(step))
}

impl PatternBank {
    /// Banco vacío (todos los pasos apagados).
    pub fn new() -> Self {
        Self {
            rows: std::array::from_fn(|_| AtomicU32::new(0)),
        }
    }

    fn slot(&self, pattern: PatternIndex, track: Track) -> Option<&AtomicU32> {
        self.rows.get(pattern.get() * DRUM_TRACKS + track.index())
    }

    /// Fila de una pista en un patrón (RT).
    pub fn row(&self, pattern: PatternIndex, track: Track) -> u32 {
        self.slot(pattern, track)
            .map_or(0, |slot| slot.load(Ordering::Relaxed))
    }

    /// Estado de un paso (RT).
    pub fn step(&self, pattern: PatternIndex, track: Track, step: StepIndex) -> Step {
        step_in_row(self.row(pattern, track), step)
    }

    /// Cambia un paso (hilo de la GUI).
    pub fn set_step(&self, pattern: PatternIndex, track: Track, step: StepIndex, value: Step) {
        if let Some(slot) = self.slot(pattern, track) {
            // Un solo escritor (la GUI): leer y escribir no compite con nadie más.
            let row = slot.load(Ordering::Relaxed);
            slot.store(with_step(row, step, value), Ordering::Relaxed);
        }
    }

    /// Copia de las 8 filas de un patrón (COPY).
    pub fn pattern(&self, pattern: PatternIndex) -> PatternRows {
        std::array::from_fn(|i| Track::from_index(i).map_or(0, |t| self.row(pattern, t)))
    }

    /// Sustituye las 8 filas de un patrón (PASTE, CLEAR, carga de un kit).
    pub fn set_pattern(&self, pattern: PatternIndex, rows: PatternRows) {
        for (track, row) in Track::ALL.into_iter().zip(rows) {
            if let Some(slot) = self.slot(pattern, track) {
                slot.store(row, Ordering::Relaxed);
            }
        }
    }

    /// `true` si ningún paso del patrón suena.
    pub fn is_empty(&self, pattern: PatternIndex) -> bool {
        self.pattern(pattern).iter().all(|row| *row == 0)
    }
}

/// Fila vacía con `DRUM_STEPS` pasos apagados (comprobación en compilación del ancho).
const _: () = assert!(DRUM_STEPS * STEP_BITS <= u32::BITS as usize);

#[cfg(test)]
mod tests {
    use super::*;

    fn p(i: usize) -> PatternIndex {
        PatternIndex::new(i).unwrap()
    }

    #[test]
    fn starts_empty() {
        let bank = PatternBank::new();
        for pattern in PatternIndex::all() {
            assert!(bank.is_empty(pattern));
        }
    }

    #[test]
    fn every_step_round_trips() {
        let bank = PatternBank::new();
        let value = |pi: usize, t: usize, s: usize| match (pi + t + s) % 3 {
            0 => Step::Off,
            1 => Step::Normal,
            _ => Step::Accent,
        };
        for pattern in PatternIndex::all() {
            for track in Track::ALL {
                for step in StepIndex::all() {
                    let v = value(pattern.get(), track.index(), step.get());
                    bank.set_step(pattern, track, step, v);
                }
            }
        }
        for pattern in PatternIndex::all() {
            for track in Track::ALL {
                for step in StepIndex::all() {
                    let v = value(pattern.get(), track.index(), step.get());
                    assert_eq!(bank.step(pattern, track, step), v);
                }
            }
        }
    }

    #[test]
    fn unused_code_reads_as_off() {
        let bank = PatternBank::new();
        bank.set_pattern(p(0), [u32::MAX; DRUM_TRACKS]);
        let s0 = StepIndex::new(0).unwrap();
        assert_eq!(bank.step(p(0), Track::Kick, s0), Step::Off);
    }

    #[test]
    fn copy_and_paste_touch_only_their_pattern() {
        let bank = PatternBank::new();
        let s = StepIndex::new(4).unwrap();
        bank.set_step(p(0), Track::Snare, s, Step::Accent);
        bank.set_step(p(2), Track::Kick, s, Step::Normal);
        let copied = bank.pattern(p(0));
        bank.set_pattern(p(1), copied);
        assert_eq!(bank.pattern(p(1)), bank.pattern(p(0)));
        assert_eq!(bank.step(p(2), Track::Kick, s), Step::Normal);
        bank.set_pattern(p(1), [0; DRUM_TRACKS]);
        assert!(bank.is_empty(p(1)));
        assert!(!bank.is_empty(p(0)));
    }
}
