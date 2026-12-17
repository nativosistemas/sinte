//! Estado compartido del estudio: solo atómicos (data-model «Estado compartido»). La GUI pide
//! (tipo de pista, selección, PLAY, REC, ir a) y el audio publica (posición, estado, picos).

use super::arrangement::TrackIndex;
use super::params::{StudioParamId, StudioParams};
use crate::constants::STUDIO_MAX_TRACKS;
use crate::drums::DrumShared;
use crate::metrics::EngineMetrics;
use crate::param_store::{ParamSource, ParamStore, ParamStoreOf};
use crate::sampler::SamplerShared;
use crate::singer::SingerShared;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};

const EMPTY: u8 = 0;
const NONE_SELECTED: u8 = u8::MAX;
const NO_LOCATE: u64 = u64::MAX;

/// Tipo de pista.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackKind {
    /// Motor de Sinte.
    Sinte,
    /// Motor de Sinte Drums.
    Drums,
    /// Motor de Sinte Sampler (spec 014).
    Sampler,
    /// Motor de Sinte Voz (spec 022).
    Singer,
}

impl TrackKind {
    /// Los cuatro tipos.
    pub const ALL: [Self; 4] = [Self::Sinte, Self::Drums, Self::Sampler, Self::Singer];

    const fn code(self) -> u8 {
        match self {
            Self::Sinte => 1,
            Self::Drums => 2,
            Self::Sampler => 3,
            Self::Singer => 4,
        }
    }

    const fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Sinte),
            2 => Some(Self::Drums),
            3 => Some(Self::Sampler),
            4 => Some(Self::Singer),
            _ => None,
        }
    }

    /// Rótulo de la GUI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sinte => "SINTE",
            Self::Drums => "DRUMS",
            Self::Sampler => "SAMPLER",
            Self::Singer => "VOZ",
        }
    }

    /// Clave estable del archivo de proyecto.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Sinte => "sinte",
            Self::Drums => "drums",
            Self::Sampler => "sampler",
            Self::Singer => "voz",
        }
    }

    /// Tipo a partir de su clave.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }
}

/// Lo compartido de una ranura: tipo, sonido de cada motor, métricas y pico.
#[derive(Debug)]
pub struct TrackSlotShared {
    kind: AtomicU8,
    /// Parámetros del motor de Sinte de esta ranura.
    pub synth: Arc<ParamStore>,
    /// Estado de la caja de esta ranura (parámetros, patrones, posición).
    pub drums: Arc<DrumShared>,
    /// Parámetros y sample que suena del sampler de esta ranura.
    pub sampler: Arc<SamplerShared>,
    /// Parámetros y sílaba actual de la voz de esta ranura (spec 022).
    pub singer: Arc<SingerShared>,
    /// Métricas de la ranura (voces y pico), para el panel incrustado.
    pub metrics: Arc<EngineMetrics>,
    peak_l: AtomicU32,
    peak_r: AtomicU32,
}

impl TrackSlotShared {
    fn new() -> Self {
        let metrics = Arc::new(EngineMetrics::new());
        Self {
            kind: AtomicU8::new(EMPTY),
            synth: Arc::new(ParamStore::new()),
            drums: Arc::new(DrumShared::new(Arc::clone(&metrics))),
            sampler: Arc::new(SamplerShared::new(Arc::clone(&metrics))),
            singer: Arc::new(SingerShared::new(Arc::clone(&metrics))),
            metrics,
            peak_l: AtomicU32::new(0),
            peak_r: AtomicU32::new(0),
        }
    }

    /// Tipo, o `None` si la ranura está vacía.
    pub fn kind(&self) -> Option<TrackKind> {
        TrackKind::from_code(self.kind.load(Ordering::Relaxed))
    }

    /// Fija el tipo (`None` vacía la ranura).
    pub fn set_kind(&self, kind: Option<TrackKind>) {
        self.kind
            .store(kind.map_or(EMPTY, TrackKind::code), Ordering::Relaxed);
    }

    /// Acumula el pico `|muestra|` por canal (RT). Los bits de un `f32` no negativo crecen con
    /// su valor, así que `fetch_max` sobre los bits es el máximo.
    pub fn record_peak(&self, left: f32, right: f32) {
        let bits = |x: f32| x.abs().min(f32::MAX).to_bits();
        self.peak_l.fetch_max(bits(left), Ordering::Relaxed);
        self.peak_r.fetch_max(bits(right), Ordering::Relaxed);
    }

    /// Pico desde la última lectura; lo reinicia.
    pub fn take_peak(&self) -> (f32, f32) {
        (
            f32::from_bits(self.peak_l.swap(0, Ordering::Relaxed)),
            f32::from_bits(self.peak_r.swap(0, Ordering::Relaxed)),
        )
    }
}

/// Estado compartido entre la GUI y el audio del estudio.
#[derive(Debug)]
pub struct StudioShared {
    /// Mezcla y transporte.
    pub params: ParamStoreOf<StudioParamId>,
    /// Métricas del motor (las del stream).
    pub metrics: Arc<EngineMetrics>,
    slots: [TrackSlotShared; STUDIO_MAX_TRACKS],
    selected: AtomicU8,
    play_request: AtomicBool,
    record_request: AtomicBool,
    locate_request: AtomicU64,
    position: AtomicU64,
    playing: AtomicBool,
    recording: AtomicBool,
}

impl StudioShared {
    /// Estudio vacío: sin pistas, parado en el compás 1.
    pub fn new(metrics: Arc<EngineMetrics>) -> Self {
        Self {
            params: ParamStoreOf::new(),
            metrics,
            slots: std::array::from_fn(|_| TrackSlotShared::new()),
            selected: AtomicU8::new(NONE_SELECTED),
            play_request: AtomicBool::new(false),
            record_request: AtomicBool::new(false),
            locate_request: AtomicU64::new(NO_LOCATE),
            position: AtomicU64::new(0),
            playing: AtomicBool::new(false),
            recording: AtomicBool::new(false),
        }
    }

    /// Ranura de una pista.
    pub fn slot(&self, track: TrackIndex) -> &TrackSlotShared {
        // `TrackIndex < 8` por construcción; `get` + la primera ranura evitan el camino de panic.
        let [first, ..] = &self.slots;
        self.slots.get(track.get()).unwrap_or(first)
    }

    /// Pistas ocupadas, en orden, con su tipo.
    pub fn tracks(&self) -> impl Iterator<Item = (TrackIndex, TrackKind)> + '_ {
        TrackIndex::all().filter_map(|t| self.slot(t).kind().map(|k| (t, k)))
    }

    /// Primera ranura libre.
    pub fn first_free(&self) -> Option<TrackIndex> {
        TrackIndex::all().find(|t| self.slot(*t).kind().is_none())
    }

    /// Pista seleccionada.
    pub fn selected(&self) -> Option<TrackIndex> {
        TrackIndex::new(usize::from(self.selected.load(Ordering::Relaxed)))
    }

    /// Selecciona una pista (o ninguna).
    pub fn select(&self, track: Option<TrackIndex>) {
        let code = track.map_or(NONE_SELECTED, |t| {
            u8::try_from(t.get()).unwrap_or(NONE_SELECTED)
        });
        self.selected.store(code, Ordering::Relaxed);
    }

    /// Pide arrancar o parar el transporte.
    pub fn request_play(&self, playing: bool) {
        self.play_request.store(playing, Ordering::Relaxed);
    }

    /// Último PLAY/STOP pedido.
    pub fn play_requested(&self) -> bool {
        self.play_request.load(Ordering::Relaxed)
    }

    /// Pide grabar o dejar de grabar.
    pub fn request_record(&self, recording: bool) {
        self.record_request.store(recording, Ordering::Relaxed);
    }

    /// Último REC pedido.
    pub fn record_requested(&self) -> bool {
        self.record_request.load(Ordering::Relaxed)
    }

    /// Pide llevar el cursor a `tick`.
    pub fn request_locate(&self, tick: u64) {
        self.locate_request
            .store(tick.min(NO_LOCATE - 1), Ordering::Relaxed);
    }

    /// Recoge la petición de ir a una posición, si hay (RT).
    pub fn take_locate(&self) -> Option<u64> {
        let tick = self.locate_request.swap(NO_LOCATE, Ordering::Relaxed);
        (tick != NO_LOCATE).then_some(tick)
    }

    /// Publica el estado del transporte (lo llama el audio).
    pub fn publish(&self, position: u64, playing: bool, recording: bool) {
        self.position.store(position, Ordering::Relaxed);
        self.playing.store(playing, Ordering::Relaxed);
        self.recording.store(recording, Ordering::Relaxed);
    }

    /// Posición del cursor (ticks).
    pub fn position(&self) -> u64 {
        self.position.load(Ordering::Relaxed)
    }

    /// `true` si el transporte corre.
    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }

    /// `true` si se está grabando.
    pub fn is_recording(&self) -> bool {
        self.recording.load(Ordering::Relaxed)
    }
}

impl ParamSource for StudioShared {
    type Snapshot = StudioParams;

    fn snapshot(&self) -> StudioParams {
        let mut values = [0.0; StudioParamId::COUNT];
        self.params.fill_values(&mut values);
        StudioParams::from_values(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shared() -> StudioShared {
        StudioShared::new(Arc::new(EngineMetrics::new()))
    }

    fn t(i: usize) -> TrackIndex {
        TrackIndex::new(i).unwrap_or_else(|| unreachable!())
    }

    #[test]
    fn slots_start_empty_and_take_kinds() {
        let s = shared();
        assert_eq!(s.tracks().count(), 0);
        assert_eq!(s.first_free(), Some(t(0)));
        s.slot(t(0)).set_kind(Some(TrackKind::Drums));
        s.slot(t(2)).set_kind(Some(TrackKind::Sinte));
        let tracks: Vec<_> = s.tracks().collect();
        assert_eq!(
            tracks,
            vec![(t(0), TrackKind::Drums), (t(2), TrackKind::Sinte)]
        );
        assert_eq!(s.first_free(), Some(t(1)));
        s.slot(t(0)).set_kind(None);
        assert_eq!(s.slot(t(0)).kind(), None);
    }

    #[test]
    fn kinds_round_trip_by_key() {
        for kind in TrackKind::ALL {
            assert_eq!(TrackKind::from_key(kind.key()), Some(kind));
        }
        assert_eq!(TrackKind::from_key("guitar"), None);
    }

    #[test]
    fn selection_and_requests() {
        let s = shared();
        assert_eq!(s.selected(), None);
        s.select(Some(t(3)));
        assert_eq!(s.selected(), Some(t(3)));
        s.select(None);
        assert_eq!(s.selected(), None);
        s.request_play(true);
        s.request_record(true);
        assert!(s.play_requested() && s.record_requested());
        assert_eq!(s.take_locate(), None);
        s.request_locate(7_680);
        assert_eq!(s.take_locate(), Some(7_680));
        assert_eq!(s.take_locate(), None);
        s.publish(42, true, false);
        assert_eq!(
            (s.position(), s.is_playing(), s.is_recording()),
            (42, true, false)
        );
    }

    #[test]
    fn peaks_accumulate_the_maximum_and_reset() {
        let s = shared();
        let slot = s.slot(t(1));
        slot.record_peak(0.2, -0.7);
        slot.record_peak(-0.5, 0.1);
        assert_eq!(slot.take_peak(), (0.5, 0.7));
        assert_eq!(slot.take_peak(), (0.0, 0.0));
    }

    #[test]
    fn snapshot_reflects_the_store() {
        let s = shared();
        s.params.set(StudioParamId::TEMPO, 90.0).unwrap_or_default();
        assert!((s.snapshot().tempo() - 90.0).abs() < f32::EPSILON);
    }
}
