//! Plugin CLAP «Sinte Sampler» (spec 014, `contracts/plugin.md`): mismo modelo de hilos que
//! «Sinte». El panel y el audio solo se hablan por atómicos (`SamplerShared`) y colas `rtrb`
//! (notas del panel y swaps de sample del `SampleLoader`).

use super::params::{from_host_id, host_id};
use crate::editor::Editor;
use crate::params::{from_host, to_host};
use crate::plugin::{Output, PanelNotes, budget_ns, note_event, sample_rate_hz};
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
use clack_plugin::plugin::features::{INSTRUMENT, SAMPLER, STEREO};
use clack_plugin::prelude::*;
use clack_plugin::utils::ClapId;
use sinte_core::constants::EVENT_QUEUE_CAPACITY;
use sinte_core::sampler::{Sampler, SamplerParamId, SamplerShared};
use sinte_core::{
    EngineMetrics, EventConsumer, NoteEvent, ParamSource, SampleRate, StreamState, event_queue,
};
use sinte_gui::layout::sampler::{CANVAS_H, CANVAS_W};
use sinte_preset::sampler::loader::SampleLoader;
use std::cell::RefCell;
use std::ops::Bound;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Identificador único del plugin. NUNCA cambia.
pub const SAMPLER_PLUGIN_ID: &str = "rs.sinte.sampler";
/// Nombre que muestra el DAW.
pub const SAMPLER_PLUGIN_NAME: &str = "Sinte Sampler";

/// Tamaño base del editor (el lienzo del sampler).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub const SAMPLER_BASE: GuiSize = GuiSize {
    width: CANVAS_W as u32,
    height: CANVAS_H as u32,
};

/// Tipo marcador del plugin.
#[derive(Debug, Clone, Copy)]
pub struct SamplerPlugin;

impl Plugin for SamplerPlugin {
    type AudioProcessor<'a> = SamplerAudio<'a>;
    type Shared<'a> = SamplerPluginShared;
    type MainThread<'a> = SamplerMainThread<'a>;

    fn declare_extensions(
        builder: &mut PluginExtensions<Self>,
        _shared: Option<&SamplerPluginShared>,
    ) {
        builder
            .register::<PluginAudioPorts>()
            .register::<PluginNotePorts>()
            .register::<PluginParams>()
            .register::<PluginState>()
            .register::<PluginGui>();
    }
}

impl clack_plugin::entry::DefaultPluginFactory for SamplerPlugin {
    fn get_descriptor() -> PluginDescriptor {
        PluginDescriptor::new(SAMPLER_PLUGIN_ID, SAMPLER_PLUGIN_NAME)
            .with_vendor("Sinte")
            .with_version(env!("CARGO_PKG_VERSION"))
            .with_description("Sampler that plays a WAV file across the keyboard")
            .with_features([INSTRUMENT, SAMPLER, STEREO])
    }

    fn new_shared(_host: HostSharedHandle<'_>) -> Result<SamplerPluginShared, PluginError> {
        Ok(SamplerPluginShared::new())
    }

    fn new_main_thread<'a>(
        _host: HostMainThreadHandle<'a>,
        shared: &'a SamplerPluginShared,
    ) -> Result<SamplerMainThread<'a>, PluginError> {
        Ok(SamplerMainThread {
            shared,
            editor: RefCell::new(Editor::with_base(SAMPLER_BASE)),
        })
    }
}

/// Estado compartido por todos los hilos del plugin.
#[derive(Debug)]
pub struct SamplerPluginShared {
    /// Parámetros, métricas y sample que suena.
    pub sampler: Arc<SamplerShared>,
    /// Cargador: único productor de swaps; su hilo `sample-loader` vive con el plugin.
    pub loader: Arc<SampleLoader>,
    /// Qué sabe el anfitrión de cada parámetro.
    pub sync: HostSync<SamplerParamId>,
    panel_notes: PanelNotes,
    panel_queue: Mutex<Option<EventConsumer>>,
}

impl PluginShared<'_> for SamplerPluginShared {}

impl Default for SamplerPluginShared {
    fn default() -> Self {
        Self::new()
    }
}

impl SamplerPluginShared {
    /// Estado inicial: parámetros por defecto y sin sample.
    pub fn new() -> Self {
        let metrics = Arc::new(EngineMetrics::new());
        let sampler = Arc::new(SamplerShared::new(Arc::clone(&metrics)));
        let (producer, consumer) = event_queue(EVENT_QUEUE_CAPACITY, metrics);
        Self {
            sync: HostSync::new(&sampler.params),
            sampler,
            loader: Arc::new(SampleLoader::detached()),
            panel_notes: PanelNotes(Arc::new(Mutex::new(producer))),
            panel_queue: Mutex::new(Some(consumer)),
        }
    }

    /// Destino para las notas que toca el panel.
    pub fn panel_notes(&self) -> PanelNotes {
        self.panel_notes.clone()
    }

    fn host_param(&self, event: &ParamValueEvent) {
        let Some(id) = event.param_id().and_then(|id| from_host_id(id.get())) else {
            return;
        };
        if let Some(value) = from_host(id, event.value()) {
            self.sync.host_set(&self.sampler.params, id, value);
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
        self.sync.collect(&self.sampler.params, |notice| {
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
pub struct SamplerMainThread<'a> {
    /// Estado compartido.
    pub shared: &'a SamplerPluginShared,
    /// Ventana del panel.
    pub editor: RefCell<Editor>,
}

impl<'a> PluginMainThread<'a, SamplerPluginShared> for SamplerMainThread<'a> {}

/// Procesador de audio: existe mientras el plugin está activo.
pub struct SamplerAudio<'a> {
    shared: &'a SamplerPluginShared,
    synth: Synth<Sampler>,
    panel_queue: Option<EventConsumer>,
    sample_rate_hz: u32,
}

impl SamplerAudio<'_> {
    fn drain_panel_notes(&mut self) {
        let Some(queue) = &mut self.panel_queue else {
            return;
        };
        while let Some(event) = queue.pop() {
            self.synth.handle_event(event);
        }
    }

    /// Eventos del primer frame de un tramo: parámetros y notas.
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
            self.synth.set_params(&self.shared.sampler.snapshot());
        }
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
        let metrics = &self.shared.sampler.metrics;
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

impl<'a> PluginAudioProcessor<'a, SamplerPluginShared, SamplerMainThread<'a>> for SamplerAudio<'a> {
    fn activate(
        _host: HostAudioProcessorHandle<'a>,
        _main_thread: &SamplerMainThread<'a>,
        shared: &'a SamplerPluginShared,
        audio_config: PluginAudioConfiguration,
    ) -> Result<Self, PluginError> {
        let sample_rate_hz = sample_rate_hz(audio_config.sample_rate);
        let sample_rate = SampleRate::for_device(sample_rate_hz)
            .map_err(|_| PluginError::Message("frecuencia de muestreo fuera de rango"))?;
        let panel_queue = shared.panel_queue.lock().ok().and_then(|mut q| q.take());
        shared.sampler.metrics.set_state(StreamState::Running);
        // El motor nuevo (otra frecuencia) arranca con el sample ya cargado: sin releer el
        // archivo (no hay `sample_loaded` nuevo) y la altura sale de la frecuencia del sample.
        let (mut sampler, link) = Sampler::new(sample_rate, Arc::clone(&shared.sampler));
        sampler.set_params_immediate(&shared.sampler.snapshot());
        let (buffer, id) = shared.loader.current_sample();
        sampler.set_sample_immediate(buffer, id);
        shared.loader.attach_synced(link, id);
        Ok(Self {
            shared,
            synth: Synth::with_engine(sampler),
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
        let started = Instant::now();
        let frames = audio.frames_count();
        self.synth.set_params(&self.shared.sampler.snapshot());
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

    fn deactivate(self, _main_thread: &SamplerMainThread<'a>) {
        let metrics = &self.shared.sampler.metrics;
        metrics.set_state(StreamState::Stopped);
        metrics.set_active_voices(0);
        if let Ok(mut slot) = self.shared.panel_queue.lock() {
            *slot = self.panel_queue;
        }
        // El motor (y su `Arc` del sample) se suelta aquí, en el hilo principal.
        drop(self.synth);
        self.shared.loader.service();
    }

    fn reset(&mut self) {
        self.synth.handle_event(NoteEvent::AllNotesOff);
    }
}

impl clack_extensions::params::PluginAudioProcessorParams for SamplerAudio<'_> {
    fn flush(&mut self, input: &InputEvents, output: &mut OutputEvents) {
        self.shared.apply_host_params(input);
        self.shared.notify_host(output, 0);
    }
}
