//! Motor dual (research R7): formantes o banco según ENGINE, con fundido al cambiar. Sin banco o
//! con ENGINE en formantes, la salida es exactamente la del motor de formantes (spec 022).

use super::VoiceBank;
use super::backend::BankBackend;
use super::link::{BankSender, bank_link};
use crate::constants::{ENGINE_CROSSFADE_MS, SINGER_CONTROL_FRAMES};
use crate::frame::SampleRate;
use crate::singer::backend::{VoiceBackend, VoiceFrame};
use crate::singer::formant::FormantBackend;
use std::sync::Arc;

/// Motor elegido con ENGINE.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum EngineChoice {
    /// Síntesis de formantes (spec 022).
    #[default]
    Formant,
    /// Banco de voz grabado (spec 023).
    Bank,
}

impl EngineChoice {
    /// Clave estable (archivos, CLI).
    pub const fn key(self) -> &'static str {
        match self {
            Self::Formant => "formantes",
            Self::Bank => "banco",
        }
    }

    /// Motor de una clave.
    pub fn from_key(key: &str) -> Option<Self> {
        [Self::Formant, Self::Bank]
            .into_iter()
            .find(|e| e.key() == key)
    }

    /// Motor del índice del parámetro (0 = formantes, 1 = banco).
    pub const fn from_index(index: usize) -> Self {
        if index == 1 {
            Self::Bank
        } else {
            Self::Formant
        }
    }
}

/// Formantes + banco.
#[derive(Debug)]
pub struct DualBackend {
    formant: FormantBackend,
    bank: BankBackend,
    sender: Option<BankSender>,
    current: EngineChoice,
    /// Frames que faltan del fundido (0 = sin fundido).
    fade_left: u32,
    fade_len: u32,
}

impl DualBackend {
    /// Lado no-RT de la cola de bancos (una sola vez).
    pub fn take_bank_sender(&mut self) -> Option<BankSender> {
        self.sender.take()
    }

    /// Pone un banco sin cola (antes de sonar, fuera del audio).
    pub fn set_bank_immediate(&mut self, bank: Option<Arc<VoiceBank>>) {
        self.bank.set_bank_immediate(bank);
    }

    /// `true` si hay un banco cargado.
    pub const fn has_bank(&self) -> bool {
        self.bank.has_bank()
    }
}

impl VoiceBackend for DualBackend {
    fn has_bank(&self) -> bool {
        self.bank.has_bank()
    }

    fn new(sample_rate: SampleRate) -> Self {
        let (sender, link) = bank_link();
        let fade = sample_rate.samples_for_ms(ENGINE_CROSSFADE_MS).max(1);
        Self {
            formant: FormantBackend::new(sample_rate),
            bank: BankBackend::with_link(sample_rate, link),
            sender: Some(sender),
            current: EngineChoice::Formant,
            fade_left: 0,
            fade_len: fade,
        }
    }

    fn cancel_pending(&mut self) {
        self.bank.cancel_pending();
    }

    fn reset(&mut self, seed: u64) {
        self.formant.reset(seed);
        self.bank.reset(seed);
        self.fade_left = 0;
    }

    fn render(&mut self, frame: &VoiceFrame, out: &mut [f32]) {
        let mut banked = [0.0f32; SINGER_CONTROL_FRAMES];
        let len = out.len().min(SINGER_CONTROL_FRAMES);
        let Some(banked) = banked.get_mut(..len) else {
            return;
        };
        // El banco sigue la articulación aunque no se oiga (para entrar sin saltos).
        self.bank.render(frame, banked);
        let want = if frame.engine == EngineChoice::Bank && self.bank.has_bank() {
            EngineChoice::Bank
        } else {
            EngineChoice::Formant
        };
        if want != self.current {
            self.current = want;
            self.fade_left = self.fade_len;
        }
        if self.fade_left == 0 {
            match self.current {
                EngineChoice::Formant => self.formant.render(frame, out),
                EngineChoice::Bank => {
                    for (y, b) in out.iter_mut().zip(banked.iter()) {
                        *y = *b;
                    }
                }
            }
            return;
        }
        self.formant.render(frame, out);
        let total = f32::from(u16::try_from(self.fade_len).unwrap_or(u16::MAX)).max(1.0);
        for (y, b) in out.iter_mut().zip(banked.iter()) {
            let left = f32::from(u16::try_from(self.fade_left).unwrap_or(u16::MAX));
            // Fracción del motor nuevo.
            let to_new = 1.0 - left / total;
            let to_bank = match self.current {
                EngineChoice::Bank => to_new,
                EngineChoice::Formant => 1.0 - to_new,
            };
            *y = *y * (1.0 - to_bank) + b * to_bank;
            self.fade_left = self.fade_left.saturating_sub(1);
        }
    }
}
