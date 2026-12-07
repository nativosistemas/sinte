//! Almacén de parámetros sin locks compartido entre la GUI y el hilo de audio.

use crate::params::{OscillatorParams, ParamError, ParamId, ParamTable};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Fuente de parámetros leída por el hilo de audio.
///
/// Contrato: `snapshot` es wait-free, no reserva memoria y nunca hace panic.
pub trait ParamSource: Send + Sync {
    /// Instantánea tipada que consume el motor.
    type Snapshot;
    /// Instantánea tipada de los parámetros.
    fn snapshot(&self) -> Self::Snapshot;
}

/// Almacén de los parámetros de Sinte.
pub type ParamStore = ParamStoreOf<ParamId>;

/// Parámetros guardados como bits de `f32` en atómicos (`Relaxed`: valores independientes).
///
/// El búfer se reserva una sola vez al crearlo (nunca en el hilo de audio).
#[derive(Debug)]
pub struct ParamStoreOf<Id: ParamTable> {
    values: Box<[AtomicU32]>,
    /// Un bit por parámetro: el usuario lo está editando (arrastre en curso).
    editing: AtomicU64,
    _ids: std::marker::PhantomData<fn() -> Id>,
}

/// Bit de `id` en la máscara de edición (`COUNT <= 64` lo comprueba [`ParamStoreOf::new`]).
fn edit_bit<Id: ParamTable>(id: Id) -> u64 {
    1u64.checked_shl(u32::try_from(id.index()).unwrap_or(u32::MAX))
        .unwrap_or(0)
}

impl<Id: ParamTable> Default for ParamStoreOf<Id> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Id: ParamTable> ParamStoreOf<Id> {
    /// Límite de la máscara de edición.
    const FITS_EDIT_MASK: () = assert!(Id::COUNT <= u64::BITS as usize);

    /// Almacén con los valores por defecto.
    pub fn new() -> Self {
        let () = Self::FITS_EDIT_MASK;
        Self {
            values: Id::all()
                .iter()
                .map(|id| AtomicU32::new(id.spec().default.to_bits()))
                .collect(),
            editing: AtomicU64::new(0),
            _ids: std::marker::PhantomData,
        }
    }

    fn slot(&self, id: Id) -> Option<&AtomicU32> {
        // `id.index() < COUNT` por contrato de `ParamTable`; `get` evita el panic igualmente.
        self.values.get(id.index())
    }

    /// Asigna un valor validado y devuelve el valor efectivamente aplicado.
    ///
    /// # Errors
    /// [`ParamError::NotFinite`] si el valor no es finito; el valor anterior se conserva.
    pub fn set(&self, id: Id, value: f32) -> Result<f32, ParamError> {
        let applied = id.spec().sanitize(value)?;
        if let Some(slot) = self.slot(id) {
            slot.store(applied.to_bits(), Ordering::Relaxed);
        }
        Ok(applied)
    }

    /// Valor actual.
    pub fn get(&self, id: Id) -> f32 {
        self.slot(id).map_or(id.spec().default, |slot| {
            f32::from_bits(slot.load(Ordering::Relaxed))
        })
    }

    /// Restablece el valor por defecto.
    pub fn reset(&self, id: Id) {
        if let Some(slot) = self.slot(id) {
            slot.store(id.spec().default.to_bits(), Ordering::Relaxed);
        }
    }

    /// Marca el inicio de un gesto de edición (p. ej. el arrastre de una perilla). Un
    /// anfitrión de plugins lo usa para grabar la automatización como un solo gesto.
    pub fn begin_edit(&self, id: Id) {
        self.editing.fetch_or(edit_bit(id), Ordering::Relaxed);
    }

    /// Marca el final del gesto de edición de `id`.
    pub fn end_edit(&self, id: Id) {
        self.editing.fetch_and(!edit_bit(id), Ordering::Relaxed);
    }

    /// Termina todos los gestos de edición (la ventana que los inició se cerró).
    pub fn end_all_edits(&self) {
        self.editing.store(0, Ordering::Relaxed);
    }

    /// `true` mientras dura un gesto de edición de `id` (wait-free).
    pub fn is_editing(&self, id: Id) -> bool {
        self.editing.load(Ordering::Relaxed) & edit_bit(id) != 0
    }

    /// Escribe en `out` el valor de cada parámetro por índice (RT: sin reservas).
    pub fn fill_values(&self, out: &mut [f32]) {
        for (dst, id) in out.iter_mut().zip(Id::all()) {
            *dst = self.get(*id);
        }
    }
}

impl ParamStore {
    /// Valores crudos de todos los parámetros.
    pub fn values(&self) -> [f32; ParamId::COUNT] {
        ParamId::ALL.map(|id| self.get(id))
    }
}

impl ParamSource for ParamStore {
    type Snapshot = OscillatorParams;

    fn snapshot(&self) -> OscillatorParams {
        OscillatorParams::from_values(&self.values())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Waveform;
    use std::sync::Arc;

    #[test]
    fn starts_with_defaults() {
        let s = ParamStore::new();
        assert_eq!(s.snapshot(), OscillatorParams::default());
    }

    #[test]
    fn set_clamps_and_returns_applied() {
        let s = ParamStore::new();
        assert_eq!(s.set(ParamId::Pan, 5.0), Ok(1.0));
        assert_eq!(s.get(ParamId::Pan), 1.0);
    }

    #[test]
    fn set_rejects_nan_and_keeps_previous() {
        let s = ParamStore::new();
        s.set(ParamId::Fine, 25.0).unwrap();
        assert_eq!(s.set(ParamId::Fine, f32::NAN), Err(ParamError::NotFinite));
        assert_eq!(s.get(ParamId::Fine), 25.0);
    }

    #[test]
    fn reset_restores_default() {
        let s = ParamStore::new();
        s.set(ParamId::Volume, 0.1).unwrap();
        s.reset(ParamId::Volume);
        assert_eq!(s.get(ParamId::Volume), 0.8);
    }

    #[test]
    fn edit_gestures_are_tracked_per_parameter() {
        let s = ParamStore::new();
        assert!(ParamId::ALL.iter().all(|id| !s.is_editing(*id)));
        s.begin_edit(ParamId::Cutoff);
        s.begin_edit(ParamId::ReverbMix);
        assert!(s.is_editing(ParamId::Cutoff) && s.is_editing(ParamId::ReverbMix));
        assert!(!s.is_editing(ParamId::Pan));
        s.end_edit(ParamId::Cutoff);
        assert!(!s.is_editing(ParamId::Cutoff) && s.is_editing(ParamId::ReverbMix));
        s.end_all_edits();
        assert!(!s.is_editing(ParamId::ReverbMix));
    }

    #[test]
    fn shared_between_threads() {
        let s = Arc::new(ParamStore::new());
        let writer = Arc::clone(&s);
        std::thread::spawn(move || {
            writer.set(ParamId::Waveform, 4.0).unwrap();
        })
        .join()
        .unwrap();
        assert_eq!(s.snapshot().waveform, Waveform::Saw);
    }
}
