//! Sincronización de parámetros con el DAW. El panel escribe directamente en el
//! [`ParamStore`]; aquí se detecta qué cambió sin que el anfitrión lo sepa y se le avisa
//! (valor y gesto de edición) para que mueva sus controles y grabe la automatización.
//!
//! Solo atómicos: se usa desde el hilo de audio (RT-safe, Principio I) y, con el plugin
//! desactivado, desde el hilo principal.

#[allow(unused_imports)]
use sinte_core::ParamStore;
use sinte_core::{ParamId, ParamStoreOf, ParamTable};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Aviso para el anfitrión.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HostNotice<Id = ParamId> {
    /// El usuario empieza a mover un control del panel.
    GestureBegin(Id),
    /// Nuevo valor (del motor) de un parámetro cambiado desde el panel.
    Value(Id, f32),
    /// El usuario suelta el control.
    GestureEnd(Id),
}

impl<Id: Copy> HostNotice<Id> {
    /// Parámetro del aviso.
    pub const fn param(&self) -> Id {
        match *self {
            Self::GestureBegin(id) | Self::Value(id, _) | Self::GestureEnd(id) => id,
        }
    }
}

/// Lo que el anfitrión sabe de cada parámetro (Sinte o la caja de ritmos, spec 009).
#[derive(Debug)]
pub struct HostSync<Id: ParamTable = ParamId> {
    /// Último valor (bits de `f32`) que el anfitrión envió o recibió. Se reserva al crearlo.
    known: Box<[AtomicU32]>,
    /// Un bit por parámetro: gesto abierto ante el anfitrión.
    gestures: AtomicU64,
    _ids: std::marker::PhantomData<fn() -> Id>,
}

fn bit<Id: ParamTable>(id: Id) -> u64 {
    1u64.checked_shl(u32::try_from(id.index()).unwrap_or(u32::MAX))
        .unwrap_or(0)
}

impl<Id: ParamTable> HostSync<Id> {
    /// Parte de que el anfitrión conoce los valores actuales de `store`.
    pub fn new(store: &ParamStoreOf<Id>) -> Self {
        Self {
            known: Id::all()
                .iter()
                .map(|id| AtomicU32::new(store.get(*id).to_bits()))
                .collect(),
            gestures: AtomicU64::new(0),
            _ids: std::marker::PhantomData,
        }
    }

    fn known(&self, id: Id) -> Option<&AtomicU32> {
        self.known.get(id.index())
    }

    /// El anfitrión fija un parámetro (automatización, su propia interfaz). No genera aviso
    /// de vuelta. Los valores no finitos se ignoran.
    pub fn host_set(&self, store: &ParamStoreOf<Id>, id: Id, value: f32) {
        if let (Ok(applied), Some(known)) = (store.set(id, value), self.known(id)) {
            known.store(applied.to_bits(), Ordering::Relaxed);
        }
    }

    /// Da por conocidos todos los valores actuales (tras cargar el estado: el anfitrión
    /// vuelve a leerlos él mismo).
    pub fn mark_all_known(&self, store: &ParamStoreOf<Id>) {
        for id in Id::all() {
            if let Some(known) = self.known(*id) {
                known.store(store.get(*id).to_bits(), Ordering::Relaxed);
            }
        }
    }

    /// Emite los avisos pendientes, en orden. Un cambio sin arrastre (clic, rueda, preset)
    /// se envuelve en un gesto completo.
    pub fn collect(&self, store: &ParamStoreOf<Id>, mut emit: impl FnMut(HostNotice<Id>)) {
        let open = self.gestures.load(Ordering::Relaxed);
        for id in Id::all().iter().copied() {
            let Some(known) = self.known(id) else {
                continue;
            };
            let editing = store.is_editing(id);
            let was_open = open & bit(id) != 0;
            let bits = store.get(id).to_bits();
            let changed = known.swap(bits, Ordering::Relaxed) != bits;
            if (editing || changed) && !was_open {
                emit(HostNotice::GestureBegin(id));
            }
            if changed {
                emit(HostNotice::Value(id, f32::from_bits(bits)));
            }
            if !editing && (was_open || changed) {
                emit(HostNotice::GestureEnd(id));
            }
            if editing != was_open {
                self.gestures.fetch_xor(bit(id), Ordering::Relaxed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use HostNotice::{GestureBegin, GestureEnd, Value};

    fn notices(sync: &HostSync, store: &ParamStore) -> Vec<HostNotice> {
        let mut out = Vec::new();
        sync.collect(store, |n| out.push(n));
        out
    }

    #[test]
    fn nothing_to_report_at_rest() {
        let store = ParamStore::new();
        let sync = HostSync::new(&store);
        assert_eq!(notices(&sync, &store), []);
    }

    #[test]
    fn a_click_is_reported_as_a_whole_gesture_once() {
        let store = ParamStore::new();
        let sync = HostSync::new(&store);
        store.set(ParamId::Waveform, 4.0).unwrap();
        assert_eq!(
            notices(&sync, &store),
            [
                GestureBegin(ParamId::Waveform),
                Value(ParamId::Waveform, 4.0),
                GestureEnd(ParamId::Waveform)
            ]
        );
        assert_eq!(notices(&sync, &store), []);
    }

    #[test]
    fn a_drag_is_one_gesture_with_many_values() {
        let store = ParamStore::new();
        let sync = HostSync::new(&store);
        store.begin_edit(ParamId::Cutoff);
        assert_eq!(notices(&sync, &store), [GestureBegin(ParamId::Cutoff)]);
        store.set(ParamId::Cutoff, 500.0).unwrap();
        assert_eq!(notices(&sync, &store), [Value(ParamId::Cutoff, 500.0)]);
        assert_eq!(notices(&sync, &store), []);
        store.set(ParamId::Cutoff, 800.0).unwrap();
        store.end_edit(ParamId::Cutoff);
        assert_eq!(
            notices(&sync, &store),
            [Value(ParamId::Cutoff, 800.0), GestureEnd(ParamId::Cutoff)]
        );
        assert_eq!(notices(&sync, &store), []);
    }

    #[test]
    fn host_changes_are_not_echoed() {
        let store = ParamStore::new();
        let sync = HostSync::new(&store);
        sync.host_set(&store, ParamId::Pan, 5.0);
        assert_eq!(store.get(ParamId::Pan), 1.0, "saneado");
        sync.host_set(&store, ParamId::Pan, f32::NAN);
        assert_eq!(store.get(ParamId::Pan), 1.0, "no finito: se ignora");
        assert_eq!(notices(&sync, &store), []);
    }

    #[test]
    fn loaded_state_is_not_reported() {
        let store = ParamStore::new();
        let sync = HostSync::new(&store);
        store.set(ParamId::Volume, 0.2).unwrap();
        store.set(ParamId::ReverbMix, 0.7).unwrap();
        sync.mark_all_known(&store);
        assert_eq!(notices(&sync, &store), []);
    }

    #[test]
    fn a_preset_reports_every_changed_parameter() {
        let store = ParamStore::new();
        let sync = HostSync::new(&store);
        store.set(ParamId::Volume, 0.2).unwrap();
        store.set(ParamId::ReverbMix, 0.7).unwrap();
        let values: Vec<_> = notices(&sync, &store)
            .into_iter()
            .filter(|n| matches!(n, Value(..)))
            .collect();
        assert_eq!(
            values,
            [Value(ParamId::Volume, 0.2), Value(ParamId::ReverbMix, 0.7)]
        );
    }
}
