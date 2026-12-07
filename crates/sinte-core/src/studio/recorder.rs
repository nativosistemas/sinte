//! Mensajes de grabación del audio a la GUI (data-model «Toma»): la posición de cada nota en vivo
//! es la del bloque en que sonó. Cola `rtrb` de capacidad fija; si se llena, el mensaje se descarta
//! y se cuenta como evento descartado (nunca se bloquea el audio).

use super::arrangement::TrackIndex;
use crate::constants::STUDIO_RECORDER_QUEUE_CAPACITY;
use crate::events::NoteEvent;
use crate::metrics::EngineMetrics;
use std::sync::Arc;

/// Lo que el audio cuenta de una toma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecorderMessage {
    /// Empieza una toma en `track` en la posición `tick`.
    Started {
        /// Pista que graba.
        track: TrackIndex,
        /// Posición (ticks).
        tick: u64,
    },
    /// Nota en vivo (On, Off o `AllNotesOff`) que sonó en `tick`.
    Note {
        /// Posición (ticks).
        tick: u64,
        /// Evento.
        event: NoteEvent,
    },
    /// Termina la toma en `tick`.
    Stopped {
        /// Posición (ticks).
        tick: u64,
    },
}

/// Extremo del audio.
pub struct RecorderProducer {
    inner: rtrb::Producer<RecorderMessage>,
    metrics: Arc<EngineMetrics>,
}

/// Extremo de la GUI.
pub struct RecorderConsumer {
    inner: rtrb::Consumer<RecorderMessage>,
}

impl std::fmt::Debug for RecorderProducer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecorderProducer").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for RecorderConsumer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecorderConsumer").finish_non_exhaustive()
    }
}

/// Crea la cola de grabación. Reserva memoria solo aquí.
pub fn recorder_channel(metrics: Arc<EngineMetrics>) -> (RecorderProducer, RecorderConsumer) {
    let (inner, rx) = rtrb::RingBuffer::new(STUDIO_RECORDER_QUEUE_CAPACITY);
    (
        RecorderProducer { inner, metrics },
        RecorderConsumer { inner: rx },
    )
}

impl RecorderProducer {
    /// Publica un mensaje (RT, wait-free). Devuelve `false` si se descartó.
    pub fn push(&mut self, message: RecorderMessage) -> bool {
        let pushed = self.inner.push(message).is_ok();
        if !pushed {
            self.metrics.record_dropped_event();
        }
        pushed
    }
}

impl RecorderConsumer {
    /// Siguiente mensaje, si hay.
    pub fn pop(&mut self) -> Option<RecorderMessage> {
        self.inner.pop().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fifo_and_drop_counting() {
        let metrics = Arc::new(EngineMetrics::new());
        let (mut tx, mut rx) = recorder_channel(Arc::clone(&metrics));
        for i in 0..STUDIO_RECORDER_QUEUE_CAPACITY as u64 {
            assert!(tx.push(RecorderMessage::Stopped { tick: i }));
        }
        assert!(!tx.push(RecorderMessage::Stopped { tick: 0 }));
        assert_eq!(metrics.snapshot().dropped_events, 1);
        assert_eq!(rx.pop(), Some(RecorderMessage::Stopped { tick: 0 }));
    }
}
