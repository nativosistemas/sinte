//! Intercambio de samples entre hilos sin bloqueos (research R4).
//!
//! El lado no-RT (`SampleLoader`) empuja [`SampleSwap`] por una cola `rtrb`; el motor devuelve
//! por otra cola el `Arc` que deja de usar, para que la última referencia (y la liberación de
//! hasta 88 MiB) nunca se suelte en el hilo de audio.

use super::buffer::SampleBuffer;
use crate::constants::{SAMPLE_RETIRE_QUEUE, SAMPLE_SWAP_QUEUE};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;

/// Sustitución del sample: `None` descarga el sample actual.
#[derive(Debug)]
pub struct SampleSwap {
    /// Sample nuevo.
    pub buffer: Option<Arc<SampleBuffer>>,
    /// Identificador creciente de la carga (0 = sin sample).
    pub id: u64,
}

/// Extremo no-RT de las colas del motor (lo usa `SampleLoader`).
#[derive(Debug)]
pub struct SampleLink {
    /// Sustituciones hacia el motor.
    pub swaps: Producer<SampleSwap>,
    /// Samples que el motor ya no usa (se sueltan en el lado no-RT).
    pub retired: Consumer<Arc<SampleBuffer>>,
}

/// Extremo RT de las colas (vive dentro del `Sampler`).
#[derive(Debug)]
pub(crate) struct EngineLink {
    pub(crate) swaps: Consumer<SampleSwap>,
    pub(crate) retired: Producer<Arc<SampleBuffer>>,
}

/// Crea las dos colas (reserva aquí, nunca en el hilo de audio).
pub(crate) fn channel() -> (SampleLink, EngineLink) {
    let (swap_tx, swap_rx) = RingBuffer::new(SAMPLE_SWAP_QUEUE);
    let (retire_tx, retire_rx) = RingBuffer::new(SAMPLE_RETIRE_QUEUE);
    (
        SampleLink {
            swaps: swap_tx,
            retired: retire_rx,
        },
        EngineLink {
            swaps: swap_rx,
            retired: retire_tx,
        },
    )
}
