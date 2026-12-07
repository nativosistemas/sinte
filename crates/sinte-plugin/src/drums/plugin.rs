//! Plugin CLAP «Sinte Drums» (spec 009, `contracts/plugin.md`): mismo modelo de hilos que
//! «Sinte». El panel y el audio solo se hablan por atómicos (`DrumShared`) y una cola `rtrb`.

use super::params::{from_host_id, host_id};
use super::transport::host_transport;
use crate::editor::Editor;
use crate::params::{from_host, to_host};
use crate::plugin::{Output, PanelNotes, budget_ns, live_seed, note_event, sample_rate_hz};
use crate::sync::{HostNotice, HostSync};
use crate::synth::Synth;
use clack_extensions::audio_ports::PluginAudioPorts;
use clack_extensions::gui::{GuiSize, PluginGui};
use clack_extensions::note_ports::PluginNotePorts;
use clack_extensions::params::PluginParams;
use clack_extensions::state::PluginState;
use clack_plugin::events::event_types::{
    ParamGestureBeginEvent, ParamGestureEndEvent, ParamValueEvent,
};
use clack_plugin::events::io::{EventBatch, InputEvents, OutputEvents};
use clack_plugin::events::spaces::CoreEventSpace;
use clack_plugin::events::{Pckn, UnknownEvent};
use clack_plugin::plugin::features::{DRUM_MACHINE, INSTRUMENT, STEREO};
use clack_plugin::prelude::*;
use clack_plugin::utils::ClapId;
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::drums::{DrumMachine, DrumParamId, DrumShared};
use sinte_core::{
    EngineMetrics, EventConsumer, NoteEvent, ParamSource, SampleRate, StreamState, event_queue,
};
use sinte_gui::layout::drums::{CANVAS_H, CANVAS_W};
use std::cell::RefCell;
use std::ops::Bound;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Identificador único del plugin. NUNCA cambia.
pub const DRUMS_PLUGIN_ID: &str = "rs.sinte.drums";
/// Nombre que muestra el DAW.
pub const DRUMS_PLUGIN_NAME: &str = "Sinte Drums";

/// Tamaño base del editor (el lienzo de la caja).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub const DRUMS_BASE: GuiSize = GuiSize {
    width: CANVAS_W as u32,
    height: CANVAS_H as u32,
};

/// Tipo marcador del plugin.
#[derive(Debug, Clone, Copy)]
pub struct DrumsPlugin;

impl Plugin for DrumsPlugin {
    type AudioProcessor<'a> = DrumsAudio<'a>;
    type Shared<'a> = DrumsShared;
    type MainThread<'a> = DrumsMainThread<'a>;

    fn declare_extensions(builder: &mut PluginExtensions<Self>, _shared: Option<&DrumsShared>) {
        builder
            .register::<PluginAudioPorts>()
            .register::<PluginNotePorts>()
            .register::<PluginParams>()
            .register::<PluginState>()
            .register::<PluginGui>();
    }
}

impl clack_plugin::entry::DefaultPluginFactory for DrumsPlugin {
    fn get_descriptor() -> PluginDescriptor {
        PluginDescriptor::new(DRUMS_PLUGIN_ID, DRUMS_PLUGIN_NAME)
            .with_vendor("Sinte")
            .with_version(env!("CARGO_PKG_VERSION"))
            .with_description("Synthesized drum machine with a 16-step sequencer")
            .with_features([INSTRUMENT, DRUM_MACHINE, STEREO])
    }

    fn new_shared(_host: HostSharedHandle<'_>) -> Result<DrumsShared, PluginError> {
        Ok(DrumsShared::new())
    }

    fn new_main_thread<'a>(
        _host: HostMainThreadHandle<'a>,
        shared: &'a DrumsShared,
    ) -> Result<DrumsMainThread<'a>, PluginError> {
        Ok(DrumsMainThread {
            shared,
            editor: RefCell::new(Editor::with_base(DRUMS_BASE)),
        })
    }
}

/// Estado compartido por todos los hilos del plugin.
#[derive(Debug)]
pub struct DrumsShared {
    /// Parámetros, banco de patrones y métricas (SEQ empieza en OFF: su valor por defecto).
    pub drums: Arc<DrumShared>,
    /// Qué sabe el anfitrión de cada parámetro.
    pub sync: HostSync<DrumParamId>,
    /// `true` mientras el anfitrión marca tempo y transporte (el panel lo muestra).
    pub host_transport: Arc<AtomicBool>,
    panel_notes: PanelNotes,
    panel_queue: Mutex<Option<EventConsumer>>,
}

impl PluginShared<'_> for DrumsShared {}

impl Default for DrumsShared {
    fn default() -> Self {
        Self::new()
    }
}

impl DrumsShared {
    /// Estado inicial: parámetros por defecto (SEQ en OFF), banco vacío.
    pub fn new() -> Self {
        let metrics = Arc::new(EngineMetrics::new());
        let drums = Arc::new(DrumShared::new(Arc::clone(&metrics)));
        let (producer, consumer) = event_queue(EVENT_QUEUE_CAPACITY, metrics);
        Self {
            sync: HostSync::new(&drums.params),
            drums,
            host_transport: Arc::new(AtomicBool::new(false)),
            panel_notes: PanelNotes(Arc::new(Mutex::new(producer))),
            panel_queue: Mutex::new(Some(consumer)),
        }
    }

    /// Destino para los golpes que toca el panel.
    pub fn panel_notes(&self) -> PanelNotes {
        self.panel_notes.clone()
    }

    fn host_param(&self, event: &ParamValueEvent) {
        let Some(id) = event.param_id().and_then(|id| from_host_id(id.get())) else {
            return;
        };
        if let Some(value) = from_host(id, event.value()) {
            self.sync.host_set(&self.drums.params, id, value);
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

    /// Envía al anfitrión los cambios hechos desde el panel (RT-safe).
    pub fn notify_host(&self, output: &mut OutputEvents, time: u32) {
        self.sync.collect(&self.drums.params, |notice| {
            let id = notice.param();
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
pub struct DrumsMainThread<'a> {
    /// Estado compartido.
    pub shared: &'a DrumsShared,
    /// Ventana del panel.
    pub editor: RefCell<Editor>,
}

impl<'a> PluginMainThread<'a, DrumsShared> for DrumsMainThread<'a> {}

/// Procesador de audio: existe mientras el plugin está activo.
pub struct DrumsAudio<'a> {
    shared: &'a DrumsShared,
    synth: Synth<DrumMachine>,
    panel_queue: Option<EventConsumer>,
    sample_rate_hz: u32,
}

impl DrumsAudio<'_> {
    fn drain_panel_notes(&mut self) {
        let Some(queue) = &mut self.panel_queue else {
            return;
        };
        while let Some(event) = queue.pop() {
            self.synth.handle_event(event);
        }
    }

    /// Eventos del primer frame de un tramo: parámetros, transporte y notas.
    fn handle_events<'e>(&mut self, events: impl Iterator<Item = &'e UnknownEvent>) {
        let mut params_changed = false;
        for event in events {
            let Some(event) = event.as_core_event() else {
                continue;
            };
            match event {
                CoreEventSpace::ParamValue(change) => {
                    self.shared.host_param(change);
                    params_changed = true;
                }
                CoreEventSpace::Transport(transport) => {
                    self.set_transport(host_transport(Some(transport)));
                }
                other => {
                    if let Some(note) = note_event(&other) {
                        self.synth.handle_event(note);
                    }
                }
            }
        }
        if params_changed {
            self.synth.set_params(&self.shared.drums.snapshot());
        }
    }

    fn set_transport(&mut self, transport: Option<sinte_core::drums::HostTransport>) {
        self.shared
            .host_transport
            .store(transport.is_some(), Ordering::Relaxed);
        self.synth.engine_mut().set_host_transport(transport);
    }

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

    fn publish_metrics(&mut self, frames: u32, started: Instant) {
        let metrics = &self.shared.drums.metrics;
        metrics.set_active_voices(sinte_core::Instrument::active_voices(self.synth.engine()));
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

impl<'a> PluginAudioProcessor<'a, DrumsShared, DrumsMainThread<'a>> for DrumsAudio<'a> {
    fn activate(
        _host: HostAudioProcessorHandle<'a>,
        _main_thread: &DrumsMainThread<'a>,
        shared: &'a DrumsShared,
        audio_config: PluginAudioConfiguration,
    ) -> Result<Self, PluginError> {
        let sample_rate_hz = sample_rate_hz(audio_config.sample_rate);
        let sample_rate = SampleRate::for_device(sample_rate_hz)
            .map_err(|_| PluginError::Message("frecuencia de muestreo fuera de rango"))?;
        let panel_queue = shared.panel_queue.lock().ok().and_then(|mut q| q.take());
        shared.drums.metrics.set_state(StreamState::Running);
        let mut machine = DrumMachine::new(sample_rate, live_seed(), Arc::clone(&shared.drums));
        machine.set_params_immediate(&shared.drums.snapshot());
        Ok(Self {
            shared,
            synth: Synth::with_engine(machine),
            panel_queue,
            sample_rate_hz,
        })
    }

    fn process(
        &mut self,
        process: Process,
        mut audio: Audio,
        events: Events,
    ) -> Result<ProcessStatus, PluginError> {
        let started = Instant::now();
        let frames = audio.frames_count();
        self.synth.set_params(&self.shared.drums.snapshot());
        self.set_transport(host_transport(process.transport));
        self.drain_panel_notes();
        let mut port = audio.output_port(0);
        let mut channels = match &mut port {
            Some(port) => port.channels()?.into_f32(),
            None => None,
        };
        let mut output = match &mut channels {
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
        for batch in events.input.batch() {
            let batch: EventBatch = batch;
            self.handle_events(batch.events());
            self.render_range(&mut output, batch.sample_bounds());
        }
        self.shared.notify_host(events.output, 0);
        self.publish_metrics(frames, started);
        Ok(ProcessStatus::Continue)
    }

    fn deactivate(self, _main_thread: &DrumsMainThread<'a>) {
        let metrics = &self.shared.drums.metrics;
        metrics.set_state(StreamState::Stopped);
        metrics.set_active_voices(0);
        self.shared.host_transport.store(false, Ordering::Relaxed);
        if let Ok(mut slot) = self.shared.panel_queue.lock() {
            *slot = self.panel_queue;
        }
    }

    fn reset(&mut self) {
        self.synth.handle_event(NoteEvent::AllNotesOff);
    }
}

impl clack_extensions::params::PluginAudioProcessorParams for DrumsAudio<'_> {
    fn flush(&mut self, input: &InputEvents, output: &mut OutputEvents) {
        self.shared.apply_host_params(input);
        self.shared.notify_host(output, 0);
    }
}
