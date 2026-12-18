//! Cola de bancos entre el lado no-RT y el motor (patrón del `SampleSwap`, spec 014): el banco
//! nuevo llega por una cola y el anterior vuelve por otra, para que su memoria nunca se libere
//! en el hilo de audio.

use super::VoiceBank;
use crate::constants::{BANK_RETIRE_QUEUE, BANK_SWAP_QUEUE};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;

/// Lado no-RT: manda bancos (`None` = sin banco) y suelta los retirados.
#[derive(Debug)]
pub struct BankSender {
    swaps: Producer<Option<Arc<VoiceBank>>>,
    retired: Consumer<Arc<VoiceBank>>,
}

/// Lado RT, dentro del motor.
#[derive(Debug)]
pub struct BankLink {
    pub(crate) swaps: Consumer<Option<Arc<VoiceBank>>>,
    pub(crate) retired: Producer<Arc<VoiceBank>>,
}

/// Crea las dos colas (reserva aquí, nunca en el audio).
pub fn bank_link() -> (BankSender, BankLink) {
    let (swap_tx, swap_rx) = RingBuffer::new(BANK_SWAP_QUEUE);
    let (retire_tx, retire_rx) = RingBuffer::new(BANK_RETIRE_QUEUE);
    (
        BankSender {
            swaps: swap_tx,
            retired: retire_rx,
        },
        BankLink {
            swaps: swap_rx,
            retired: retire_tx,
        },
    )
}

impl BankSender {
    /// Manda un banco al motor. Si la cola está llena, lo devuelve.
    ///
    /// # Errors
    /// El banco, si no cupo.
    pub fn send(&mut self, bank: Option<Arc<VoiceBank>>) -> Result<(), Option<Arc<VoiceBank>>> {
        self.drain_retired();
        self.swaps.push(bank).map_err(|rtrb::PushError::Full(b)| b)
    }

    /// Suelta los bancos que el motor ya no usa.
    pub fn drain_retired(&mut self) {
        while self.retired.pop().is_ok() {}
    }
}
