//! Letra en vivo (research R9): la GUI envía una [`LyricSheet`] ya analizada por una cola `rtrb`
//! y el motor devuelve la anterior por otra cola, para que nunca se libere memoria en el hilo de
//! audio (el mismo patrón que `SampleSwap`, spec 014).

use super::syllable::SungSyllable;
use crate::constants::SINGER_LYRIC_QUEUE_CAPACITY;
use rtrb::{Consumer, Producer, RingBuffer};

/// Letra analizada para cantar en vivo: una sílaba por pulsación.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LyricSheet {
    syllables: Box<[SungSyllable]>,
}

impl LyricSheet {
    /// Hoja con estas sílabas (se reserva fuera del audio).
    pub fn new(syllables: Vec<SungSyllable>) -> Self {
        Self {
            syllables: syllables.into_boxed_slice(),
        }
    }

    /// Sílaba `index` (RT).
    pub fn get(&self, index: usize) -> Option<SungSyllable> {
        self.syllables.get(index).copied()
    }

    /// Sílabas.
    pub fn len(&self) -> usize {
        self.syllables.len()
    }

    /// `true` si no tiene sílabas.
    pub fn is_empty(&self) -> bool {
        self.syllables.is_empty()
    }
}

/// Orden de la GUI al motor.
#[derive(Debug)]
pub enum LyricCommand {
    /// Hoja nueva (el cursor vuelve a 0).
    Sheet(Box<LyricSheet>),
    /// Vuelve al principio de la letra.
    Reset,
}

/// Extremo no-RT (GUI).
#[derive(Debug)]
pub struct LyricSender {
    commands: Producer<LyricCommand>,
    retired: Consumer<Box<LyricSheet>>,
}

/// Extremo RT (dentro de `Singer`).
#[derive(Debug)]
pub struct LyricLink {
    commands: Consumer<LyricCommand>,
    retired: Producer<Box<LyricSheet>>,
}

/// Crea las dos colas (reserva aquí, nunca en el hilo de audio).
pub fn lyric_link() -> (LyricSender, LyricLink) {
    let (tx, rx) = RingBuffer::new(SINGER_LYRIC_QUEUE_CAPACITY);
    let (retire_tx, retire_rx) = RingBuffer::new(SINGER_LYRIC_QUEUE_CAPACITY);
    (
        LyricSender {
            commands: tx,
            retired: retire_rx,
        },
        LyricLink {
            commands: rx,
            retired: retire_tx,
        },
    )
}

impl LyricSender {
    /// Envía una hoja nueva. Primero libera las hojas retiradas.
    ///
    /// # Errors
    /// Devuelve la hoja si la cola está llena (el motor todavía no tomó la anterior).
    pub fn send(&mut self, sheet: Box<LyricSheet>) -> Result<(), Box<LyricSheet>> {
        self.collect_retired();
        self.commands
            .push(LyricCommand::Sheet(sheet))
            .map_err(|rtrb::PushError::Full(command)| match command {
                LyricCommand::Sheet(sheet) => sheet,
                LyricCommand::Reset => Box::default(),
            })
    }

    /// Vuelve al principio de la letra. `false` si la cola está llena.
    pub fn reset(&mut self) -> bool {
        self.collect_retired();
        self.commands.push(LyricCommand::Reset).is_ok()
    }

    /// Libera las hojas que el motor ya no usa.
    pub fn collect_retired(&mut self) {
        while self.retired.pop().is_ok() {}
    }
}

impl LyricLink {
    /// Saca la siguiente orden, si la hay y si hay lugar para devolver la hoja actual (RT).
    pub(crate) fn next_command(&mut self) -> Option<LyricCommand> {
        if self.retired.slots() == 0 {
            return None;
        }
        self.commands.pop().ok()
    }

    /// Devuelve una hoja al lado no-RT (RT). Hay lugar: `next_command` lo comprobó.
    pub(crate) fn retire(&mut self, sheet: Box<LyricSheet>) {
        // Si aun así no cupiera, se conserva viva en vez de liberarla en el audio.
        if let Err(rtrb::PushError::Full(sheet)) = self.retired.push(sheet) {
            std::mem::forget(sheet);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unnecessary_box_returns)]
mod tests {
    use super::*;
    use crate::singer::{Phone, Syllable};

    fn sheet(n: usize) -> Box<LyricSheet> {
        let s = Syllable::new(&[Phone::A], "a").unwrap();
        Box::new(LyricSheet::new(vec![SungSyllable::Syllable(s); n]))
    }

    #[test]
    fn sheets_travel_and_come_back() {
        let (mut tx, mut rx) = lyric_link();
        tx.send(sheet(3)).unwrap();
        let Some(LyricCommand::Sheet(s)) = rx.next_command() else {
            panic!("sin hoja");
        };
        assert_eq!(s.len(), 3);
        rx.retire(s);
        tx.collect_retired();
        assert!(tx.reset());
        assert!(matches!(rx.next_command(), Some(LyricCommand::Reset)));
    }

    #[test]
    fn a_full_queue_returns_the_sheet() {
        let (mut tx, _rx) = lyric_link();
        tx.send(sheet(1)).unwrap();
        tx.send(sheet(2)).unwrap();
        assert_eq!(tx.send(sheet(3)).unwrap_err().len(), 3);
    }
}
