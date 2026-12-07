//! Plugin CLAP: estado compartido, hilo principal y procesador de audio.
//!
//! Hilos (modelo de CLAP): [`SinteShared`] se comparte entre todos; [`SinteMainThread`]
//! vive en el hilo principal del DAW; [`SinteAudio`] en su hilo de audio. Igual que en la
//! aplicación, el panel y el audio solo se hablan por el `ParamStore` (atómicos) y una cola
//! `rtrb` de notas (Principio I).

use crate::editor::Editor;
use crate::params::{from_host, from_host_id, host_id, to_host};
use crate::sync::{HostNotice, HostSync};
use crate::synth::Synth;
use clack_extensions::audio_ports::PluginAudioPorts;
use clack_extensions::gui::PluginGui;
use clack_extensions::note_ports::PluginNotePorts;
use clack_extensions::params::PluginParams;
use clack_extensions::state::PluginState;
use clack_plugin::events::event_types::{
    ParamGestureBeginEvent, ParamGestureEndEvent, ParamValueEvent,
};
use clack_plugin::events::io::{EventBatch, InputEvents, OutputEvents};
use clack_plugin::events::spaces::CoreEventSpace;
use clack_plugin::events::{Match, Pckn, UnknownEvent};
use clack_plugin::plugin::features::{INSTRUMENT, STEREO, SYNTHESIZER};
use clack_plugin::prelude::*;
use clack_plugin::utils::ClapId;
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::{
    EngineMetrics, EventConsumer, EventProducer, Note, NoteEvent, NoteSink, ParamSource,
    ParamStore, QueueFull, SampleRate, StreamState, event_queue, parse_midi,
};
use std::cell::RefCell;
use std::ops::Bound;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Identificador único del plugin (dominio inverso). NUNCA cambia: los proyectos guardados
/// localizan el plugin por él.
pub const PLUGIN_ID: &str = "rs.sinte.sinte";
/// Nombre que muestra el DAW.
pub const PLUGIN_NAME: &str = "Sinte";
/// Velocidad MIDI máxima.
const MAX_VELOCITY: f64 = 127.0;
/// Nanosegundos por segundo.
const NANOS_PER_SECOND: f64 = 1e9;

/// Tipo marcador del plugin.
#[derive(Debug, Clone, Copy)]
pub struct SintePlugin;

impl Plugin for SintePlugin {
    type AudioProcessor<'a> = SinteAudio<'a>;
    type Shared<'a> = SinteShared;
    type MainThread<'a> = SinteMainThread<'a>;

    fn declare_extensions(builder: &mut PluginExtensions<Self>, _shared: Option<&SinteShared>) {
        builder
            .register::<PluginAudioPorts>()
            .register::<PluginNotePorts>()
            .register::<PluginParams>()
            .register::<PluginState>()
            .register::<PluginGui>();
    }
}

impl DefaultPluginFactory for SintePlugin {
    fn get_descriptor() -> PluginDescriptor {
        PluginDescriptor::new(PLUGIN_ID, PLUGIN_NAME)
            .with_vendor("Sinte")
            .with_version(env!("CARGO_PKG_VERSION"))
            .with_description("Polyphonic subtractive synthesizer")
            .with_features([INSTRUMENT, SYNTHESIZER, STEREO])
    }

    fn new_shared(_host: HostSharedHandle<'_>) -> Result<SinteShared, PluginError> {
        Ok(SinteShared::new())
    }

    fn new_main_thread<'a>(
        _host: HostMainThreadHandle<'a>,
        shared: &'a SinteShared,
    ) -> Result<SinteMainThread<'a>, PluginError> {
        Ok(SinteMainThread {
            shared,
            editor: RefCell::new(Editor::default()),
        })
    }
}

/// Destino de las notas del panel: el productor de la cola, compartido entre las sucesivas
/// ventanas del editor. El cerrojo solo se toma en el hilo de la interfaz (nunca en audio).
#[derive(Debug, Clone)]
pub struct PanelNotes(pub(crate) Arc<Mutex<EventProducer>>);

impl NoteSink for PanelNotes {
    fn send(&mut self, event: NoteEvent) -> Result<(), QueueFull> {
        self.0.lock().map_err(|_| QueueFull)?.send(event)
    }
}

/// Estado compartido por todos los hilos del plugin.
#[derive(Debug)]
pub struct SinteShared {
    /// Parámetros: el panel y el anfitrión escriben, el audio lee.
    pub params: Arc<ParamStore>,
    /// Métricas del motor para el panel (carga DSP, voces, nivel).
    pub metrics: Arc<EngineMetrics>,
    /// Qué sabe el anfitrión de cada parámetro.
    pub sync: HostSync,
    /// Productor de las notas del panel.
    panel_notes: PanelNotes,
    /// Consumidor de las notas del panel mientras el plugin no está activo. `activate` lo
    /// toma y `deactivate` lo devuelve (ninguno de los dos es el callback de audio).
    panel_queue: Mutex<Option<EventConsumer>>,
}

impl PluginShared<'_> for SinteShared {}

impl Default for SinteShared {
    fn default() -> Self {
        Self::new()
    }
}

impl SinteShared {
    /// Crea el estado con los parámetros por defecto.
    pub fn new() -> Self {
        let params = Arc::new(ParamStore::new());
        let metrics = Arc::new(EngineMetrics::new());
        let (producer, consumer) = event_queue(EVENT_QUEUE_CAPACITY, Arc::clone(&metrics));
        Self {
            sync: HostSync::new(&params),
            params,
            metrics,
            panel_notes: PanelNotes(Arc::new(Mutex::new(producer))),
            panel_queue: Mutex::new(Some(consumer)),
        }
    }

    /// Destino para las notas que toca el panel.
    pub fn panel_notes(&self) -> PanelNotes {
        self.panel_notes.clone()
    }

    /// Aplica un cambio de parámetro que llega del anfitrión.
    fn host_param(&self, event: &ParamValueEvent) {
        let Some(id) = event.param_id().and_then(|id| from_host_id(id.get())) else {
            return;
        };
        if let Some(value) = from_host(id, event.value()) {
            self.sync.host_set(&self.params, id, value);
        }
    }

    /// Aplica los cambios de parámetro de una lista de eventos (sin tiempos: `flush`).
    pub fn apply_host_params(&self, input: &InputEvents) {
        for event in input {
            if let Some(CoreEventSpace::ParamValue(event)) = event.as_core_event() {
                self.host_param(event);
            }
        }
    }

    /// Envía al anfitrión los cambios hechos desde el panel (RT-safe). Si su cola de salida
    /// está llena el aviso se pierde: el valor ya está aplicado y el sonido no cambia.
    pub fn notify_host(&self, output: &mut OutputEvents, time: u32) {
        self.sync.collect(&self.params, |notice| {
            let (HostNotice::GestureBegin(id)
            | HostNotice::Value(id, _)
            | HostNotice::GestureEnd(id)) = notice;
            let Some(clap_id) = ClapId::from_raw(host_id(id)) else {
                return;
            };
            let _ = match notice {
                HostNotice::GestureBegin(_) => {
                    output.try_push(ParamGestureBeginEvent::new(time, clap_id))
                }
                HostNotice::Value(_, value) => output.try_push(ParamValueEvent::new(
                    time,
                    clap_id,
                    Pckn::match_all(),
                    to_host(id, value),
                )),
                HostNotice::GestureEnd(_) => {
                    output.try_push(ParamGestureEndEvent::new(time, clap_id))
                }
            };
        });
    }
}

/// Parte del plugin que vive en el hilo principal del DAW.
pub struct SinteMainThread<'a> {
    /// Estado compartido.
    pub shared: &'a SinteShared,
    /// Ventana del panel (mutabilidad interior: CLAP llama con `&self`, siempre en este hilo).
    pub editor: RefCell<Editor>,
}

impl<'a> PluginMainThread<'a, SinteShared> for SinteMainThread<'a> {}

/// Semilla del ruido y de PHASE RAND (no criptográfica).
pub(crate) fn live_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |d| u64::try_from(d.as_nanos()).unwrap_or(1))
}

/// Frecuencia de muestreo del anfitrión (`f64`) → Hz enteros, saturando. Único cast con
/// pérdida del módulo: el resultado se valida después con [`SampleRate::for_device`].
pub(crate) fn sample_rate_hz(sample_rate: f64) -> u32 {
    if !sample_rate.is_finite() {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let hz = sample_rate.round().clamp(0.0, f64::from(u32::MAX)) as u32;
    hz
}

/// Velocidad CLAP (`0..1`) → velocidad MIDI `1..=127`.
fn midi_velocity(velocity: f64) -> u8 {
    let scaled = (velocity * MAX_VELOCITY).round();
    if !scaled.is_finite() {
        return 1;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let velocity = scaled.clamp(1.0, MAX_VELOCITY) as u8;
    velocity
}

/// Presupuesto de tiempo (ns) de un bloque de `frames` a `sample_rate_hz`.
pub(crate) fn budget_ns(frames: u32, sample_rate_hz: u32) -> u64 {
    if sample_rate_hz == 0 {
        return 0;
    }
    let ns = f64::from(frames) * NANOS_PER_SECOND / f64::from(sample_rate_hz);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ns = ns as u64;
    ns
}

/// Nota de un evento CLAP, si la tecla es concreta y válida.
fn note_of(key: Match<u16>) -> Option<Note> {
    Note::new(u8::try_from(key.into_specific()?).ok()?)
}

/// Traduce un evento del anfitrión a un evento de nota del motor.
pub(crate) fn note_event(event: &CoreEventSpace) -> Option<NoteEvent> {
    match event {
        CoreEventSpace::NoteOn(e) => Some(NoteEvent::note_on(
            note_of(e.key())?,
            midi_velocity(e.velocity()),
        )),
        CoreEventSpace::NoteOff(e) => Some(match note_of(e.key()) {
            Some(note) => NoteEvent::NoteOff { note },
            None if e.key().is_all() => NoteEvent::AllNotesOff,
            None => return None,
        }),
        CoreEventSpace::NoteChoke(e) => Some(match note_of(e.key()) {
            Some(note) => NoteEvent::NoteOff { note },
            None => NoteEvent::AllNotesOff,
        }),
        CoreEventSpace::Midi(e) => parse_midi(&e.data()),
        _ => None,
    }
}

/// Canales de salida que entrega el anfitrión.
pub(crate) enum Output<'a> {
    Stereo(&'a mut [f32], &'a mut [f32]),
    Mono(&'a mut [f32]),
    None,
}

/// Procesador de audio: existe mientras el plugin está activo.
pub struct SinteAudio<'a> {
    shared: &'a SinteShared,
    synth: Synth,
    panel_queue: Option<EventConsumer>,
    sample_rate_hz: u32,
}

impl SinteAudio<'_> {
    /// Notas tocadas en el panel desde el bloque anterior.
    fn drain_panel_notes(&mut self) {
        let Some(queue) = &mut self.panel_queue else {
            return;
        };
        while let Some(event) = queue.pop() {
            self.synth.handle_event(event);
        }
    }

    /// Aplica los eventos que caen en el primer frame de un tramo.
    fn handle_events<'e>(&mut self, events: impl Iterator<Item = &'e UnknownEvent>) {
        let mut params_changed = false;
        for event in events {
            let Some(event) = event.as_core_event() else {
                continue;
            };
            if let CoreEventSpace::ParamValue(change) = event {
                self.shared.host_param(change);
                params_changed = true;
            } else if let Some(note) = note_event(&event) {
                self.synth.handle_event(note);
            }
        }
        if params_changed {
            self.synth.set_params(&self.shared.params.snapshot());
        }
    }

    /// Renderiza un tramo entre dos eventos.
    fn render_range(&mut self, output: &mut Output, range: (Bound<usize>, Bound<usize>)) {
        match output {
            Output::Stereo(left, right) => {
                if let (Some(left), Some(right)) = (left.get_mut(range), right.get_mut(range)) {
                    self.synth.render_stereo(left, right);
                }
            }
            Output::Mono(out) => {
                if let Some(out) = out.get_mut(range) {
                    self.synth.render_mono(out);
                }
            }
            Output::None => {}
        }
    }

    /// Renderiza el bloque aplicando cada evento en su frame exacto (FR-802).
    fn render(&mut self, input: &InputEvents, mut output: Output) {
        for batch in input.batch() {
            let batch: EventBatch = batch;
            self.handle_events(batch.events());
            self.render_range(&mut output, batch.sample_bounds());
        }
    }

    /// Publica las métricas del bloque para el panel (atómicos).
    fn publish_metrics(&mut self, frames: u32, started: Instant) {
        let metrics = &self.shared.metrics;
        metrics.set_active_voices(self.synth.engine().active_voices());
        let peak = self.synth.take_peak();
        metrics.record_output_peak(peak.l, peak.r);
        let elapsed = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
        metrics.record_callback(
            u64::from(frames),
            elapsed,
            budget_ns(frames, self.sample_rate_hz),
        );
    }
}

impl<'a> PluginAudioProcessor<'a, SinteShared, SinteMainThread<'a>> for SinteAudio<'a> {
    fn activate(
        _host: HostAudioProcessorHandle<'a>,
        _main_thread: &SinteMainThread<'a>,
        shared: &'a SinteShared,
        audio_config: PluginAudioConfiguration,
    ) -> Result<Self, PluginError> {
        let sample_rate_hz = sample_rate_hz(audio_config.sample_rate);
        let sample_rate = SampleRate::for_device(sample_rate_hz)
            .map_err(|_| PluginError::Message("frecuencia de muestreo fuera de rango"))?;
        let panel_queue = shared.panel_queue.lock().ok().and_then(|mut q| q.take());
        shared.metrics.set_state(StreamState::Running);
        Ok(Self {
            shared,
            synth: Synth::new(sample_rate, live_seed()),
            panel_queue,
            sample_rate_hz,
        })
    }

    fn process(
        &mut self,
        _process: Process,
        mut audio: Audio,
        events: Events,
    ) -> Result<ProcessStatus, PluginError> {
        // `Instant::now` usa el reloj monotónico (vDSO): no bloquea ni reserva.
        let started = Instant::now();
        let frames = audio.frames_count();
        self.synth.set_params(&self.shared.params.snapshot());
        self.drain_panel_notes();
        let mut port = audio.output_port(0);
        let mut channels = match &mut port {
            Some(port) => port.channels()?.into_f32(),
            None => None,
        };
        let output = match &mut channels {
            Some(channels) => {
                let mut channels = channels.iter_mut();
                match (channels.next(), channels.next()) {
                    (Some(left), Some(right)) => Output::Stereo(left, right),
                    (Some(mono), None) => Output::Mono(mono),
                    _ => Output::None,
                }
            }
            None => Output::None,
        };
        self.render(events.input, output);
        self.shared.notify_host(events.output, 0);
        self.publish_metrics(frames, started);
        // Siempre `Continue`: el panel puede tocar notas aunque el DAW no envíe ninguna.
        Ok(ProcessStatus::Continue)
    }

    fn deactivate(self, _main_thread: &SinteMainThread<'a>) {
        self.shared.metrics.set_state(StreamState::Stopped);
        self.shared.metrics.set_active_voices(0);
        if let Ok(mut slot) = self.shared.panel_queue.lock() {
            *slot = self.panel_queue;
        }
    }

    fn reset(&mut self) {
        self.synth.handle_event(NoteEvent::AllNotesOff);
    }
}

impl clack_extensions::params::PluginAudioProcessorParams for SinteAudio<'_> {
    fn flush(&mut self, input: &InputEvents, output: &mut OutputEvents) {
        self.shared.apply_host_params(input);
        self.shared.notify_host(output, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn velocity_maps_to_midi_and_never_to_zero() {
        assert_eq!(midi_velocity(1.0), 127);
        assert_eq!(midi_velocity(0.5), 64);
        assert_eq!(midi_velocity(0.0), 1, "un Note On nunca es un Note Off");
        assert_eq!(midi_velocity(9.0), 127);
        assert_eq!(midi_velocity(f64::NAN), 1);
    }

    #[test]
    fn sample_rate_is_rounded_and_saturated() {
        assert_eq!(sample_rate_hz(44_100.0), 44_100);
        assert_eq!(sample_rate_hz(47_999.6), 48_000);
        assert_eq!(sample_rate_hz(-1.0), 0);
        assert_eq!(sample_rate_hz(f64::NAN), 0);
        assert_eq!(sample_rate_hz(1e20), u32::MAX);
    }

    #[test]
    fn budget_is_the_block_duration() {
        assert_eq!(budget_ns(480, 48_000), 10_000_000);
        assert_eq!(budget_ns(512, 0), 0);
    }

    #[test]
    fn notes_outside_midi_range_are_ignored() {
        assert_eq!(note_of(Match::Specific(60)).map(Note::value), Some(60));
        assert_eq!(note_of(Match::Specific(128)), None);
        assert_eq!(note_of(Match::All), None);
    }

    #[test]
    fn panel_notes_reach_the_queue() {
        let shared = SinteShared::new();
        let mut sink = shared.panel_notes();
        sink.send(NoteEvent::AllNotesOff).unwrap();
        let mut queue = shared.panel_queue.lock().unwrap().take().unwrap();
        assert_eq!(queue.pop(), Some(NoteEvent::AllNotesOff));
    }
}
