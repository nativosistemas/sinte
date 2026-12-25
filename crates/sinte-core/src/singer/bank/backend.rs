//! Motor de banco (research R3, R5): convierte las unidades que anuncia el articulador en
//! fragmentos del banco y los canta con TD-PSOLA, con fundidos en el `overlap`.
//!
//! RT-safe: tres reproductores y una agenda de tamaño fijo; el banco llega y se va por
//! [`BankLink`]; sin reservas, locks ni pánicos.

use super::link::BankLink;
use super::psola::FragmentPlayer;
use super::units::{Prev, UnitKey};
use super::{Fragment, VoiceBank};
use crate::constants::{
    BANK_AIM_HORIZON_MS, BANK_PHRASE_LEVEL, BANK_SILENT_LEVEL, SINGER_CONTROL_FRAMES,
};
use crate::frame::SampleRate;
use crate::singer::backend::{VoiceBackend, VoiceFrame};
use std::sync::Arc;

/// Reproductores simultáneos (fragmento que se va, VC y CV).
const PLAYERS: usize = 3;
/// Fragmentos esperando su momento.
const AGENDA: usize = 6;
/// Fundido mínimo entre fragmentos, en segundos.
const MIN_FADE_S: f64 = 0.003;

#[derive(Debug, Clone, Copy)]
struct Scheduled {
    at: u64,
    fragment: Fragment,
}

/// Motor de banco.
#[derive(Debug)]
pub struct BankBackend {
    out_rate: f64,
    /// `BANK_AIM_HORIZON_MS` en frames de salida.
    aim_horizon: u64,
    bank: Option<Arc<VoiceBank>>,
    link: Option<BankLink>,
    /// Banco que no cupo en la cola de retiro: se reintenta en el bloque siguiente.
    retiring: Option<Arc<VoiceBank>>,
    players: [FragmentPlayer; PLAYERS],
    /// Último reproductor que empezó (el que se estira).
    newest: usize,
    agenda: [Option<Scheduled>; AGENDA],
    /// Última unidad ya convertida en fragmentos.
    last_unit: u32,
    level: f32,
}

impl BankBackend {
    /// Motor con su cola de bancos.
    pub fn with_link(sample_rate: SampleRate, link: BankLink) -> Self {
        Self {
            link: Some(link),
            ..<Self as VoiceBackend>::new(sample_rate)
        }
    }

    /// `true` si hay un banco cargado.
    pub const fn has_bank(&self) -> bool {
        self.bank.is_some()
    }

    /// Pone un banco sin pasar por la cola (antes de sonar, fuera del audio).
    pub fn set_bank_immediate(&mut self, bank: Option<Arc<VoiceBank>>) {
        self.silence();
        self.bank = bank;
    }

    fn silence(&mut self) {
        for p in &mut self.players {
            p.stop();
        }
        self.agenda = [None; AGENDA];
    }

    /// Toma un banco nuevo de la cola, solo cuando nada suena (el cambio nunca corta una nota).
    fn poll(&mut self) {
        if let (Some(old), Some(link)) = (self.retiring.take(), self.link.as_mut())
            && let Err(rtrb::PushError::Full(old)) = link.retired.push(old)
        {
            self.retiring = Some(old);
        }
        if self.players.iter().any(FragmentPlayer::is_active) {
            return;
        }
        let Some(link) = self.link.as_mut() else {
            return;
        };
        if self.retiring.is_some() {
            return;
        }
        let Ok(new) = link.swaps.pop() else {
            return;
        };
        if let Some(old) = std::mem::replace(&mut self.bank, new)
            && let Err(rtrb::PushError::Full(old)) = link.retired.push(old)
        {
            self.retiring = Some(old);
        }
        self.silence();
    }

    fn frames_out(&self, fragment_samples: u32, fragment: &Fragment) -> u64 {
        let v = f64::from(fragment_samples) * self.out_rate / f64::from(fragment.rate_hz.max(1));
        to_u64(v)
    }

    /// Convierte en fragmentos las unidades nuevas del bloque.
    fn schedule_units(&mut self, frame: &VoiceFrame) {
        let Some(bank) = self.bank.clone() else {
            return;
        };
        let pitch = bank.pitch_for(frame.f0_hz);
        for cue in frame.units.iter().flatten() {
            if cue.id <= self.last_unit {
                continue;
            }
            self.last_unit = cue.id;
            if matches!(
                cue.key,
                UnitKey::Onset {
                    prev: Prev::Silence,
                    ..
                }
            ) && self.level <= BANK_PHRASE_LEVEL
            {
                // Frase nueva después de un silencio: lo que quedaba de la anterior no suena
                // mientras sube el nivel del ataque (se oía la vocal anterior antes de la palabra).
                for p in &mut self.players {
                    p.stop();
                }
            }
            let [lead, main] = bank.fragments_for(pitch, cue.key);
            let Some(main) = main.copied() else {
                continue;
            };
            let main_at = cue
                .anchor
                .saturating_sub(self.frames_out(main.preutterance, &main));
            if let Some(lead) = lead.copied() {
                let lead_at = main_at.saturating_sub(self.frames_out(lead.preutterance, &lead));
                self.push(Scheduled {
                    at: lead_at,
                    fragment: lead,
                });
            }
            self.push(Scheduled {
                at: main_at,
                fragment: main,
            });
        }
    }

    fn push(&mut self, item: Scheduled) {
        let slot = self
            .agenda
            .iter()
            .position(Option::is_none)
            .unwrap_or_else(|| {
                // Agenda llena: se descarta el fragmento más viejo.
                self.agenda
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, s)| s.map_or(0, |s| s.at))
                    .map_or(0, |(i, _)| i)
            });
        if let Some(s) = self.agenda.get_mut(slot) {
            *s = Some(item);
        }
    }

    /// Próximo fragmento de la agenda: `(índice, cuándo)`.
    fn next_due(&self) -> Option<(usize, u64)> {
        self.agenda
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.map(|s| (i, s.at)))
            .min_by_key(|(_, at)| *at)
    }

    fn start(&mut self, item: Scheduled, now: u64) {
        let fragment = item.fragment;
        let late = now.saturating_sub(item.at);
        let skip = to_u32(u64_to_f64(late) * f64::from(fragment.rate_hz) / self.out_rate);
        let min_fade = to_u64(self.out_rate * MIN_FADE_S);
        let fade = self.frames_out(fragment.overlap, &fragment).max(min_fade);
        let fade = u32::try_from(fade).unwrap_or(u32::MAX);
        for p in &mut self.players {
            if p.is_active() {
                p.fade_out(fade);
            }
        }
        let slot = self
            .players
            .iter()
            .position(|p| !p.is_active())
            .unwrap_or_else(|| {
                self.players
                    .iter()
                    .enumerate()
                    .min_by(|a, b| a.1.gain().total_cmp(&b.1.gain()))
                    .map_or(0, |(i, _)| i)
            });
        if let Some(p) = self.players.get_mut(slot) {
            p.start(fragment, skip, fade);
            self.newest = slot;
        }
    }
}

impl VoiceBackend for BankBackend {
    fn new(sample_rate: SampleRate) -> Self {
        Self {
            out_rate: f64::from(sample_rate.hz()),
            aim_horizon: u64::from(sample_rate.hz()) * u64::from(BANK_AIM_HORIZON_MS) / 1000,
            bank: None,
            link: None,
            retiring: None,
            players: Default::default(),
            newest: 0,
            agenda: [None; AGENDA],
            last_unit: 0,
            level: 0.0,
        }
    }

    fn reset(&mut self, _seed: u64) {
        self.silence();
        self.level = 0.0;
    }

    fn cancel_pending(&mut self) {
        self.agenda = [None; AGENDA];
    }

    fn render(&mut self, frame: &VoiceFrame, out: &mut [f32]) {
        out.fill(0.0);
        self.poll();
        let Some(bank) = self.bank.clone() else {
            return;
        };
        self.schedule_units(frame);
        let f0 = frame.f0_hz;
        let len = out.len().min(SINGER_CONTROL_FRAMES);
        let mut done = 0usize;
        while done < len {
            let now = frame.now + done as u64;
            let block_end = frame.now + len as u64;
            // Fragmentos que tocan antes del fin del bloque.
            let mut until = len;
            if let Some((i, at)) = self.next_due() {
                if at <= now {
                    if let Some(item) = self.agenda.get_mut(i).and_then(Option::take) {
                        self.start(item, now);
                    }
                    continue;
                }
                if at < block_end {
                    until = usize::try_from(at - frame.now).unwrap_or(len).min(len);
                }
            }
            // El fragmento más nuevo se estira hasta el siguiente o hasta el Note Off.
            let target = self
                .next_due()
                .map(|(_, at)| at)
                .or(frame.release_at)
                .map(|at| at.saturating_sub(now))
                .filter(|left| *left <= self.aim_horizon);
            if let Some(p) = self.players.get_mut(self.newest) {
                p.aim(target, self.out_rate);
            }
            let Some(segment) = out.get_mut(done..until) else {
                break;
            };
            for p in &mut self.players {
                p.render_add(&bank, f0, self.out_rate, segment);
            }
            done = until.max(done + 1).min(len);
        }
        // Nivel (envolvente × velocidad), con rampa en el bloque.
        let target = if frame.level.is_finite() {
            frame.level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let step = (target - self.level) / f32::from(u16::try_from(len.max(1)).unwrap_or(1));
        for y in out.iter_mut().take(len) {
            self.level += step;
            *y = if y.is_finite() { *y * self.level } else { 0.0 };
        }
        self.level = target;
        if target <= BANK_SILENT_LEVEL {
            // La voz se apagó: lo que quedaba sonando no vuelve cuando sube el nivel del
            // próximo ataque (se oía la vocal anterior antes de la palabra nueva).
            for p in &mut self.players {
                p.stop();
            }
        }
    }
}

fn u64_to_f64(v: u64) -> f64 {
    #[allow(clippy::cast_precision_loss)] // contadores de frames < 2^53
    let r = v as f64;
    r
}

fn to_u64(v: f64) -> u64 {
    // Duraciones de fragmentos (≤ 30 s a 192 kHz): no negativas y chicas.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let r = if v.is_finite() && v > 0.0 {
        v as u64
    } else {
        0
    };
    r
}

fn to_u32(v: f64) -> u32 {
    u32::try_from(to_u64(v)).unwrap_or(u32::MAX)
}
