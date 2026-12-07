//! Historial de deshacer / rehacer acotado (FR-1053): guarda estados completos, que en el estudio
//! son arreglos pequeños. Fuera del hilo de audio.

use std::collections::VecDeque;

/// Estados guardados como mucho.
pub const HISTORY_DEPTH: usize = 64;

/// Historial de estados anteriores y posteriores.
#[derive(Debug, Clone)]
pub struct History<T: Clone> {
    undo: VecDeque<T>,
    redo: Vec<T>,
}

impl<T: Clone> Default for History<T> {
    fn default() -> Self {
        Self {
            undo: VecDeque::new(),
            redo: Vec::new(),
        }
    }
}

impl<T: Clone> History<T> {
    /// Guarda `before` (el estado previo a un cambio) y olvida lo rehacible.
    pub fn record(&mut self, before: T) {
        if self.undo.len() == HISTORY_DEPTH {
            self.undo.pop_front();
        }
        self.undo.push_back(before);
        self.redo.clear();
    }

    /// Deshace: devuelve el estado anterior a `current`, si hay.
    pub fn undo(&mut self, current: &T) -> Option<T> {
        let previous = self.undo.pop_back()?;
        self.redo.push(current.clone());
        Some(previous)
    }

    /// Rehace: devuelve el estado posterior a `current`, si hay.
    pub fn redo(&mut self, current: &T) -> Option<T> {
        let next = self.redo.pop()?;
        self.undo.push_back(current.clone());
        Some(next)
    }

    /// `true` si hay algo que deshacer.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// `true` si hay algo que rehacer.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Olvida todo (al abrir o crear un proyecto).
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_then_redo_round_trips() {
        let mut h = History::default();
        let mut state = 0;
        for next in 1..=3 {
            h.record(state);
            state = next;
        }
        state = h.undo(&state).unwrap_or(state);
        assert_eq!(state, 2);
        state = h.undo(&state).unwrap_or(state);
        assert_eq!(state, 1);
        state = h.redo(&state).unwrap_or(state);
        assert_eq!(state, 2);
        assert!(h.can_redo());
        h.record(state);
        assert!(!h.can_redo(), "un cambio nuevo olvida lo rehacible");
    }

    #[test]
    fn depth_is_bounded() {
        let mut h = History::default();
        for i in 0..200 {
            h.record(i);
        }
        let mut state = 200;
        let mut steps = 0;
        while let Some(previous) = h.undo(&state) {
            state = previous;
            steps += 1;
        }
        assert_eq!(steps, HISTORY_DEPTH);
        assert_eq!(state, 200 - HISTORY_DEPTH);
        assert!(!h.can_undo());
        h.clear();
        assert!(!h.can_redo());
    }
}
