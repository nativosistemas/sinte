//! Eventos de nota y colas SPSC sin locks (una por productor).

use crate::metrics::EngineMetrics;
use std::sync::Arc;
use thiserror::Error;

/// Número de nota MIDI validado (0..=127).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Note(u8);

impl Note {
    /// Nota más alta admitida.
    pub const MAX: u8 = 127;
    /// Nota más grave (0).
    pub const LOWEST: Self = Self(0);

    /// Crea una nota si `value <= 127`.
    pub const fn new(value: u8) -> Option<Self> {
        if value <= Self::MAX {
            Some(Self(value))
        } else {
            None
        }
    }

    /// Número MIDI.
    pub const fn value(self) -> u8 {
        self.0
    }
}

/// Evento de nota.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteEvent {
    /// Pulsación de nota (velocidad 1..=127).
    NoteOn {
        /// Nota.
        note: Note,
        /// Velocidad.
        velocity: u8,
    },
    /// Liberación de nota.
    NoteOff {
        /// Nota.
        note: Note,
    },
    /// Libera todas las notas (pérdida de foco, pánico MIDI).
    AllNotesOff,
}

impl NoteEvent {
    /// Construye un Note On aplicando la convención MIDI: velocidad 0 ⇒ Note Off.
    pub fn note_on(note: Note, velocity: u8) -> Self {
        match velocity.min(127) {
            0 => Self::NoteOff { note },
            velocity => Self::NoteOn { note, velocity },
        }
    }
}

/// La cola está llena; el evento se descartó.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
#[error("cola de eventos llena: evento descartado")]
pub struct QueueFull;

/// Destino de eventos de nota. Contrato: `send` nunca bloquea.
pub trait NoteSink {
    /// Envía un evento.
    ///
    /// # Errors
    /// [`QueueFull`] si no hay espacio; el descarte queda contado en las métricas.
    fn send(&mut self, event: NoteEvent) -> Result<(), QueueFull>;
}

/// Extremo productor de una cola de eventos.
pub struct EventProducer {
    inner: rtrb::Producer<NoteEvent>,
    metrics: Arc<EngineMetrics>,
}

impl std::fmt::Debug for EventProducer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventProducer")
            .field("slots", &self.inner.slots())
            .finish_non_exhaustive()
    }
}

impl NoteSink for EventProducer {
    fn send(&mut self, event: NoteEvent) -> Result<(), QueueFull> {
        self.inner.push(event).map_err(|_| {
            self.metrics.record_dropped_event();
            QueueFull
        })
    }
}

/// Extremo consumidor (hilo de audio).
pub struct EventConsumer {
    inner: rtrb::Consumer<NoteEvent>,
}

impl std::fmt::Debug for EventConsumer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventConsumer")
            .field("slots", &self.inner.slots())
            .finish_non_exhaustive()
    }
}

impl EventConsumer {
    /// Extrae el siguiente evento (RT-safe, wait-free).
    pub fn pop(&mut self) -> Option<NoteEvent> {
        self.inner.pop().ok()
    }
}

/// Crea una cola SPSC de capacidad fija (mínimo 1). Reserva memoria solo aquí.
pub fn event_queue(capacity: usize, metrics: Arc<EngineMetrics>) -> (EventProducer, EventConsumer) {
    let (producer, consumer) = rtrb::RingBuffer::new(capacity.max(1));
    (
        EventProducer {
            inner: producer,
            metrics,
        },
        EventConsumer { inner: consumer },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(v: u8) -> Note {
        Note::new(v).unwrap()
    }

    #[test]
    fn note_validation() {
        assert!(Note::new(127).is_some());
        assert!(Note::new(128).is_none());
        assert_eq!(n(60).value(), 60);
    }

    #[test]
    fn velocity_zero_is_note_off() {
        assert_eq!(
            NoteEvent::note_on(n(60), 0),
            NoteEvent::NoteOff { note: n(60) }
        );
        assert_eq!(
            NoteEvent::note_on(n(60), 200),
            NoteEvent::NoteOn {
                note: n(60),
                velocity: 127
            }
        );
    }

    #[test]
    fn queue_is_fifo() {
        let (mut tx, mut rx) = event_queue(4, Arc::new(EngineMetrics::new()));
        tx.send(NoteEvent::note_on(n(60), 100)).unwrap();
        tx.send(NoteEvent::AllNotesOff).unwrap();
        assert_eq!(
            rx.pop(),
            Some(NoteEvent::NoteOn {
                note: n(60),
                velocity: 100
            })
        );
        assert_eq!(rx.pop(), Some(NoteEvent::AllNotesOff));
        assert_eq!(rx.pop(), None);
    }

    #[test]
    fn full_queue_drops_and_counts() {
        let metrics = Arc::new(EngineMetrics::new());
        let (mut tx, _rx) = event_queue(2, Arc::clone(&metrics));
        tx.send(NoteEvent::AllNotesOff).unwrap();
        tx.send(NoteEvent::AllNotesOff).unwrap();
        assert_eq!(tx.send(NoteEvent::AllNotesOff), Err(QueueFull));
        assert_eq!(metrics.snapshot().dropped_events, 1);
    }

    #[test]
    fn zero_capacity_is_raised_to_one() {
        let (mut tx, mut rx) = event_queue(0, Arc::new(EngineMetrics::new()));
        tx.send(NoteEvent::AllNotesOff).unwrap();
        assert_eq!(rx.pop(), Some(NoteEvent::AllNotesOff));
    }
}
