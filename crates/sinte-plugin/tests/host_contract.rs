//! Tests de contrato con un anfitrión CLAP real (`clack-host`) dentro del propio proceso:
//! lo que un DAW hace con Sinte — descubrirlo, listar parámetros y puertos, tocar notas,
//! automatizar, y guardar y recuperar el proyecto (spec 008, SC-801).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use clack_extensions::audio_ports::{AudioPortInfoBuffer, PluginAudioPorts};
use clack_extensions::gui::{GuiApiType, GuiConfiguration, PluginGui};
use clack_extensions::note_ports::{NoteDialects, NotePortInfoBuffer, PluginNotePorts};
use clack_extensions::params::{ParamInfoBuffer, ParamInfoFlags, PluginParams};
use clack_extensions::state::PluginState;
use clack_host::events::event_types::{
    MidiEvent, NoteOffEvent, NoteOnEvent, ParamGestureBeginEvent, ParamValueEvent,
};
use clack_host::events::spaces::CoreEventSpace;
use clack_host::prelude::*;
use clack_host::utils::ClapId;
use clack_plugin::entry::SinglePluginEntry;
use sinte_core::ParamId;
use sinte_plugin::params::{from_host, host_id, to_host};
use sinte_plugin::{PLUGIN_ID, PLUGIN_NAME, SintePlugin};
use std::collections::HashSet;

const SAMPLE_RATE: f64 = 48_000.0;
const BLOCK: usize = 512;

struct HostShared;

impl SharedHandler<'_> for HostShared {
    fn request_restart(&self) {}
    fn request_process(&self) {}
    fn request_callback(&self) {}
}

struct TestHost;

impl HostHandlers for TestHost {
    type Shared<'a> = HostShared;
    type MainThread<'a> = ();
    type AudioProcessor<'a> = ();
}

fn entry() -> PluginEntry {
    PluginEntry::load_from_clack::<SinglePluginEntry<SintePlugin>>(c"/test/Sinte.clap").unwrap()
}

fn instance() -> PluginInstance<TestHost> {
    let info = HostInfo::new("Test DAW", "sinte", "https://example.com", "1.0").unwrap();
    let id = std::ffi::CString::new(PLUGIN_ID).unwrap();
    PluginInstance::<TestHost>::new(|()| HostShared, |_| (), &entry(), &id, &info).unwrap()
}

fn clap_id(id: ParamId) -> ClapId {
    ClapId::new(host_id(id))
}

/// Un plugin activo con su procesador en marcha.
struct Running {
    plugin: PluginInstance<TestHost>,
    audio: Option<StartedPluginAudioProcessor<TestHost>>,
    ports: AudioPorts,
}

/// Salida de un bloque: canales y eventos que el plugin envía al anfitrión.
struct Block {
    left: Vec<f32>,
    right: Vec<f32>,
    events: EventBuffer,
}

impl Running {
    fn start(mut plugin: PluginInstance<TestHost>) -> Self {
        let config = PluginAudioConfiguration {
            sample_rate: SAMPLE_RATE,
            min_frames_count: 1,
            max_frames_count: u32::try_from(BLOCK).unwrap(),
        };
        let audio = plugin.activate(|_, ()| (), config).unwrap();
        Self {
            plugin,
            audio: Some(audio.start_processing().unwrap()),
            ports: AudioPorts::with_capacity(2, 1),
        }
    }

    fn process(&mut self, input: &EventBuffer) -> Block {
        let mut channels = [vec![9.0_f32; BLOCK], vec![9.0_f32; BLOCK]];
        let mut events = EventBuffer::new();
        let mut output = self.ports.with_output_buffers([AudioPortBuffer {
            latency: 0,
            channels: AudioPortBufferType::f32_output_only(
                channels.iter_mut().map(Vec::as_mut_slice),
            ),
        }]);
        self.audio
            .as_mut()
            .unwrap()
            .process(
                &InputAudioBuffers::empty(),
                &mut output,
                &input.as_input(),
                &mut events.as_output(),
                None,
                None,
            )
            .unwrap();
        let [left, right] = channels;
        Block {
            left,
            right,
            events,
        }
    }

    fn silence(&mut self) -> Block {
        self.process(&EventBuffer::new())
    }

    fn stop(mut self) -> PluginInstance<TestHost> {
        let audio = self.audio.take().unwrap().stop_processing();
        self.plugin.deactivate(audio);
        self.plugin
    }
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |a, x| a.max(x.abs()))
}

fn note_on(time: u32, key: u16) -> NoteOnEvent {
    NoteOnEvent::new(time, Pckn::new(0u16, 0u16, key, 0u32), 0.8)
}

fn events<E: AsRef<UnknownEvent>>(list: &[E]) -> EventBuffer {
    let mut buffer = EventBuffer::new();
    for event in list {
        buffer.push(event);
    }
    buffer
}

#[test]
fn the_host_finds_one_instrument_called_sinte() {
    let entry = entry();
    let factory = entry.get_plugin_factory().unwrap();
    let descriptors: Vec<_> = factory.plugin_descriptors().collect();
    assert_eq!(descriptors.len(), 1);
    let descriptor = descriptors.first().unwrap();
    assert_eq!(descriptor.id().unwrap().to_str().unwrap(), PLUGIN_ID);
    assert_eq!(descriptor.name().unwrap().to_str().unwrap(), PLUGIN_NAME);
    let features: Vec<_> = descriptor
        .features()
        .map(|f| f.to_str().unwrap().to_owned())
        .collect();
    assert!(features.contains(&"instrument".to_owned()), "{features:?}");
}

#[test]
fn ports_are_one_note_input_and_one_stereo_output() {
    let mut plugin = instance();
    let handle = plugin.plugin_handle();
    let audio: PluginAudioPorts = handle.get_extension().unwrap();
    assert_eq!(
        audio.count(&handle, true),
        0,
        "un instrumento no tiene entrada"
    );
    assert_eq!(audio.count(&handle, false), 1);
    let mut buffer = AudioPortInfoBuffer::new();
    let port = audio.get(&handle, 0, false, &mut buffer).unwrap();
    assert_eq!(port.channel_count, 2);

    let notes: PluginNotePorts = handle.get_extension().unwrap();
    assert_eq!(notes.count(&handle, true), 1);
    assert_eq!(notes.count(&handle, false), 0);
    let mut buffer = NotePortInfoBuffer::new();
    let port = notes.get(&handle, 0, true, &mut buffer).unwrap();
    assert!(port.supported_dialects.contains(NoteDialects::CLAP));
    assert!(port.supported_dialects.contains(NoteDialects::MIDI));
}

#[test]
fn every_parameter_is_listed_automatable_and_readable() {
    let mut plugin = instance();
    let handle = plugin.plugin_handle();
    let params: PluginParams = handle.get_extension().unwrap();
    assert_eq!(params.count(&handle), 39);
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    for (index, id) in (0..).zip(ParamId::ALL) {
        let mut buffer = ParamInfoBuffer::new();
        let info = params.get_info(&handle, index, &mut buffer).unwrap();
        assert_eq!(info.id, clap_id(id));
        assert!(info.flags.contains(ParamInfoFlags::IS_AUTOMATABLE));
        assert!(info.min_value <= info.default_value && info.default_value <= info.max_value);
        assert_ne!(info.module, b"");
        ids.insert(info.id);
        names.insert(info.name.to_vec());
        // El valor inicial es el valor por defecto, y se puede mostrar como texto.
        let value = params.get_value(&handle, info.id).unwrap();
        assert!((value - info.default_value).abs() < 1e-6, "{id:?}");
        let mut text = [0_u8; 64];
        let text = params
            .value_to_text(&handle, info.id, value, &mut text)
            .unwrap();
        assert_ne!(text, b"", "{id:?}");
    }
    assert_eq!((ids.len(), names.len()), (39, 39));
    let mut buffer = ParamInfoBuffer::new();
    assert!(params.get_info(&handle, 39, &mut buffer).is_none());
}

#[test]
fn the_host_can_type_a_value_with_its_unit() {
    let mut plugin = instance();
    let handle = plugin.plugin_handle();
    let params: PluginParams = handle.get_extension().unwrap();
    let cutoff = clap_id(ParamId::Cutoff);
    let value = params.text_to_value(&handle, cutoff, c"1 kHz").unwrap();
    assert!((from_host(ParamId::Cutoff, value).unwrap() - 1_000.0).abs() < 0.5);
    let mut text = [0_u8; 64];
    let text = params
        .value_to_text(&handle, cutoff, value, &mut text)
        .unwrap();
    assert_eq!(std::str::from_utf8(text).unwrap(), "1.00 kHz");
    assert!(params.text_to_value(&handle, cutoff, c"???").is_none());
}

#[test]
fn a_note_starts_exactly_on_its_sample() {
    let mut running = Running::start(instance());
    assert_eq!(peak(&running.silence().left), 0.0, "sin notas: silencio");

    let block = running.process(&events(&[note_on(100, 69)]));
    assert_eq!(peak(block.left.get(..100).unwrap()), 0.0);
    assert_eq!(peak(block.right.get(..100).unwrap()), 0.0);
    assert!(peak(block.left.get(100..).unwrap()) > 0.05);
    assert!(peak(block.right.get(100..).unwrap()) > 0.05);
    assert!(
        block
            .left
            .iter()
            .chain(&block.right)
            .all(|x| x.abs() <= 1.0)
    );

    let off = NoteOffEvent::new(0, Pckn::new(0u16, 0u16, 69u16, 0u32), 0.0);
    running.process(&events(&[off]));
    for _ in 0..20 {
        running.silence();
    }
    assert_eq!(peak(&running.silence().left), 0.0, "la nota se apagó");
    running.stop();
}

#[test]
fn notes_also_arrive_as_raw_midi() {
    let mut running = Running::start(instance());
    let on = MidiEvent::new(0, 0, [0x90, 60, 100]);
    assert!(peak(&running.process(&events(&[on])).left) > 0.05);
    let off = MidiEvent::new(0, 0, [0x80, 60, 0]);
    running.process(&events(&[off]));
    for _ in 0..20 {
        running.silence();
    }
    assert_eq!(peak(&running.silence().left), 0.0);
    running.stop();
}

#[test]
fn automation_changes_the_sound_and_the_reported_value() {
    let mut running = Running::start(instance());
    running.process(&events(&[note_on(0, 57)]));
    assert!(peak(&running.silence().left) > 0.05);

    let volume = clap_id(ParamId::Volume);
    let mute = ParamValueEvent::new(0, volume, Pckn::match_all(), 0.0);
    let block = running.process(&events(&[mute]));
    assert!(
        block.events.is_empty(),
        "lo que manda el DAW no se le devuelve"
    );
    // El volumen se suaviza (sin clics): tras unos bloques la nota sigue pulsada pero muda.
    for _ in 0..40 {
        running.silence();
    }
    assert!(peak(&running.silence().left) < 1e-4, "volumen a cero");

    let mut plugin = running.stop();
    let handle = plugin.plugin_handle();
    let params: PluginParams = handle.get_extension().unwrap();
    assert!(params.get_value(&handle, volume).unwrap().abs() < 1e-9);
}

#[test]
fn invalid_automation_is_ignored() {
    let mut running = Running::start(instance());
    let unknown = ParamValueEvent::new(0, ClapId::new(999), Pckn::match_all(), 0.5);
    let nan = ParamValueEvent::new(0, clap_id(ParamId::Pan), Pckn::match_all(), f64::NAN);
    let far = ParamValueEvent::new(0, clap_id(ParamId::Coarse), Pckn::match_all(), 1e9);
    running.process(&events(&[unknown, nan, far]));
    let mut plugin = running.stop();
    let handle = plugin.plugin_handle();
    let params: PluginParams = handle.get_extension().unwrap();
    let value = |id| params.get_value(&handle, clap_id(id)).unwrap();
    assert!((value(ParamId::Pan) - 0.5).abs() < 1e-9, "NaN: se conserva");
    assert!((value(ParamId::Coarse) - 24.0).abs() < 1e-9, "saturado");
}

#[test]
fn the_project_state_survives_a_reload() {
    let mut saved = instance();
    let handle = saved.plugin_handle();
    let state: PluginState = handle.get_extension().unwrap();
    // El DAW mueve unos parámetros (plugin inactivo: `flush` en el hilo principal).
    let params: PluginParams = handle.get_extension().unwrap();
    let changes = events(&[
        ParamValueEvent::new(0, clap_id(ParamId::Waveform), Pckn::match_all(), 4.0),
        ParamValueEvent::new(
            0,
            clap_id(ParamId::Cutoff),
            Pckn::match_all(),
            to_host(ParamId::Cutoff, 800.0),
        ),
        ParamValueEvent::new(0, clap_id(ParamId::ReverbMix), Pckn::match_all(), 0.4),
    ]);
    let mut out = EventBuffer::new();
    let mut inactive = saved.inactive_plugin_handle().unwrap();
    params.flush(&mut inactive, &changes.as_input(), &mut out.as_output());
    assert!(out.is_empty());

    let mut bytes = Vec::new();
    state.save(&saved.plugin_handle(), &mut bytes).unwrap();
    assert!(
        std::str::from_utf8(&bytes)
            .unwrap()
            .contains("sinte-preset")
    );

    let mut loaded = instance();
    let handle = loaded.plugin_handle();
    let loaded_state: PluginState = handle.get_extension().unwrap();
    let loaded_params: PluginParams = handle.get_extension().unwrap();
    loaded_state
        .load(&loaded.plugin_handle(), &mut bytes.as_slice())
        .unwrap();
    for id in ParamId::ALL {
        let a = params.get_value(&saved.plugin_handle(), clap_id(id));
        let b = loaded_params.get_value(&loaded.plugin_handle(), clap_id(id));
        assert_eq!(a, b, "{id:?}");
    }
    let cutoff = loaded_params
        .get_value(&loaded.plugin_handle(), clap_id(ParamId::Cutoff))
        .unwrap();
    assert!((from_host(ParamId::Cutoff, cutoff).unwrap() - 800.0).abs() < 0.1);

    // Un estado corrupto se rechaza y no cambia nada.
    let corrupt = loaded_state.load(&loaded.plugin_handle(), &mut &b"basura"[..]);
    assert!(corrupt.is_err());
    let after = loaded_params.get_value(&loaded.plugin_handle(), clap_id(ParamId::Cutoff));
    assert_eq!(after, Some(cutoff));
}

#[test]
fn the_editor_is_offered_embedded_in_the_host_window() {
    let mut plugin = instance();
    let handle = plugin.plugin_handle();
    let gui: PluginGui = handle.get_extension().unwrap();
    let api = GuiApiType::default_for_current_platform().unwrap();
    let embedded = GuiConfiguration {
        api_type: api,
        is_floating: false,
    };
    let floating = GuiConfiguration {
        api_type: api,
        is_floating: true,
    };
    assert!(gui.is_api_supported(&handle, embedded));
    assert!(!gui.is_api_supported(&handle, floating));
    assert_eq!(gui.get_preferred_api(&handle), Some(embedded));
    // Se puede preguntar el tamaño antes de abrir ninguna ventana.
    let handle = plugin.plugin_handle();
    gui.create(&handle, embedded).unwrap();
    let size = gui.get_size(&handle).unwrap();
    assert_eq!((size.width, size.height), (960, 668));
    assert!(gui.can_resize(&handle));
    gui.destroy(&handle);
}

#[test]
fn the_plugin_can_be_restarted_at_another_sample_rate() {
    let mut plugin = Running::start(instance()).stop();
    for (rate, ok) in [
        (44_100.0, true),
        (192_000.0, true),
        (0.0, false),
        (1e9, false),
    ] {
        let config = PluginAudioConfiguration {
            sample_rate: rate,
            min_frames_count: 1,
            max_frames_count: 512,
        };
        match plugin.activate(|_, ()| (), config) {
            Ok(audio) => {
                assert!(ok, "{rate} Hz debería rechazarse");
                plugin.deactivate(audio);
            }
            Err(_) => assert!(!ok, "{rate} Hz debería aceptarse"),
        }
    }
}

// Los gestos del panel llegan al anfitrión como eventos de salida: se comprueba el tipo
// de evento que el DAW recibe (la lógica está cubierta en `sync.rs`).
#[test]
fn gesture_events_are_core_events() {
    let begin = ParamGestureBeginEvent::new(0, clap_id(ParamId::Cutoff));
    let buffer = events(&[begin]);
    let event = buffer.get(0).unwrap().as_core_event();
    assert!(matches!(event, Some(CoreEventSpace::ParamGestureBegin(_))));
}
