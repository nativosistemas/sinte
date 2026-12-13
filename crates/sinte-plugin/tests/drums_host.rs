//! Tests de contrato de «Sinte Drums» con un anfitrión CLAP real en proceso (`clack-host`):
//! los puntos de `specs/009-sinte-drums/contracts/plugin.md` (T055, SC-906).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use clack_extensions::params::{ParamInfoBuffer, PluginParams};
use clack_extensions::state::PluginState;
use clack_host::events::event_types::{
    NoteOnEvent, ParamValueEvent, TransportEvent, TransportFlags,
};
use clack_host::events::{EventFlags, EventHeader};
use clack_host::prelude::*;
use clack_host::utils::{BeatTime, ClapId, SecondsTime};
use sinte_core::ParamId;
use sinte_core::drums::DrumParamId;
use sinte_plugin::drums::params::host_id;
use sinte_plugin::entry::SinteEntry;
use sinte_plugin::params::to_host;
use sinte_plugin::{DRUMS_PLUGIN_ID, DRUMS_PLUGIN_NAME, PLUGIN_ID, PLUGIN_NAME};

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
    PluginEntry::load_from_clack::<SinteEntry>(c"/test/Sinte.clap").unwrap()
}

fn instance_of(id: &str) -> PluginInstance<TestHost> {
    let info = HostInfo::new("Test DAW", "sinte", "https://example.com", "1.0").unwrap();
    let id = std::ffi::CString::new(id).unwrap();
    PluginInstance::<TestHost>::new(|()| HostShared, |_| (), &entry(), &id, &info).unwrap()
}

fn drums() -> PluginInstance<TestHost> {
    instance_of(DRUMS_PLUGIN_ID)
}

fn transport(tempo: f64, position: f64, playing: bool) -> TransportEvent {
    let mut flags = TransportFlags::HAS_TEMPO | TransportFlags::HAS_BEATS_TIMELINE;
    if playing {
        flags |= TransportFlags::IS_PLAYING;
    }
    TransportEvent {
        header: EventHeader::new_core(0, EventFlags::empty()),
        flags,
        song_pos_beats: BeatTime::from_float(position),
        song_pos_seconds: SecondsTime::from_float(0.0),
        tempo,
        tempo_inc: 0.0,
        loop_start_beats: BeatTime::from_float(0.0),
        loop_end_beats: BeatTime::from_float(0.0),
        loop_start_seconds: SecondsTime::from_float(0.0),
        loop_end_seconds: SecondsTime::from_float(0.0),
        bar_start: BeatTime::from_float((position / 4.0).floor() * 4.0),
        bar_number: 0,
        time_signature_numerator: 4,
        time_signature_denominator: 4,
    }
}

fn set(id: DrumParamId, value: f32) -> ParamValueEvent {
    ParamValueEvent::new(
        0,
        ClapId::new(host_id(id)),
        Pckn::match_all(),
        to_host(id, value),
    )
}

fn note_on(time: u32, key: u16) -> NoteOnEvent {
    NoteOnEvent::new(time, Pckn::new(0u16, 0u16, key, 0u32), 0.8)
}

struct Running {
    plugin: PluginInstance<TestHost>,
    audio: Option<StartedPluginAudioProcessor<TestHost>>,
    ports: AudioPorts,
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

    /// Procesa un bloque con eventos y transporte; devuelve el canal izquierdo.
    fn process(&mut self, input: &EventBuffer, transport: Option<&TransportEvent>) -> Vec<f32> {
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
                transport,
            )
            .unwrap();
        let [left, _] = channels;
        left
    }

    fn stop(mut self) -> PluginInstance<TestHost> {
        let audio = self.audio.take().unwrap().stop_processing();
        self.plugin.deactivate(audio);
        self.plugin
    }
}

fn events<E: AsRef<UnknownEvent>>(list: &[E]) -> EventBuffer {
    let mut buffer = EventBuffer::new();
    for event in list {
        buffer.push(event);
    }
    buffer
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |a, x| a.max(x.abs()))
}

/// Pone SEQ en ON y marca el RIM en los pasos `steps` del patrón 1 (por el estado: la
/// rejilla no es un parámetro).
fn with_pattern(plugin: &mut PluginInstance<TestHost>, steps: &[usize]) {
    with_patterns(plugin, steps, steps);
}

/// Filas del patrón con el RIM en `steps`.
fn rim_rows(steps: &[usize]) -> String {
    let mut row = ['.'; 16];
    for s in steps {
        row[*s] = 'x';
    }
    let row: String = row.iter().collect();
    let empty = "................";
    format!(
        "[\"{empty}\",\"{empty}\",\"{empty}\",\"{empty}\",\"{empty}\",\"{empty}\",\"{empty}\",\"{row}\"]"
    )
}

/// SEQ en ON, patrón 1 con el RIM en `first` y patrón 2 con el RIM en `second`.
fn with_patterns(plugin: &mut PluginInstance<TestHost>, first: &[usize], second: &[usize]) {
    let (a, b) = (rim_rows(first), rim_rows(second));
    let state = format!(
        r#"{{"kit":{{"format":"sinte-drums-kit","version":1,"params":{{"rim_decay":5}},"patterns":[{a},{b}]}},"seq":1}}"#
    );
    let handle = plugin.plugin_handle();
    let ext: PluginState = handle.get_extension().unwrap();
    ext.load(&plugin.plugin_handle(), &mut state.as_bytes())
        .unwrap();
}

/// Frames (absolutos) en los que empieza un golpe tras silencio.
fn onsets(blocks: &[Vec<f32>]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut silent = usize::MAX;
    for (b, block) in blocks.iter().enumerate() {
        for (i, x) in block.iter().enumerate() {
            if x.abs() > 1e-6 {
                if silent > 200 {
                    found.push(b * BLOCK + i);
                }
                silent = 0;
            } else {
                silent = silent.saturating_add(1);
            }
        }
    }
    found
}

#[test]
fn the_factory_lists_sinte_and_sinte_drums() {
    let entry = entry();
    let factory = entry.get_plugin_factory().unwrap();
    let descriptors: Vec<_> = factory.plugin_descriptors().collect();
    // Spec 014 añade «Sinte Sampler» al final: los dos primeros no cambian.
    assert_eq!(descriptors.len(), 3);
    let ids: Vec<_> = descriptors
        .iter()
        .take(2)
        .map(|d| d.id().unwrap().to_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids, [PLUGIN_ID, DRUMS_PLUGIN_ID]);
    let names: Vec<_> = descriptors
        .iter()
        .take(2)
        .map(|d| d.name().unwrap().to_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, [PLUGIN_NAME, DRUMS_PLUGIN_NAME]);
    let features: Vec<_> = descriptors[1]
        .features()
        .map(|f| f.to_str().unwrap().to_owned())
        .collect();
    assert!(features.contains(&"drum-machine".to_owned()));
}

#[test]
fn sinte_keeps_its_35_parameters_and_drums_has_62() {
    for (id, count) in [
        (PLUGIN_ID, ParamId::COUNT),
        (DRUMS_PLUGIN_ID, DrumParamId::COUNT),
    ] {
        let mut plugin = instance_of(id);
        let handle = plugin.plugin_handle();
        let params: PluginParams = handle.get_extension().unwrap();
        assert_eq!(
            params.count(&plugin.plugin_handle()) as usize,
            count,
            "{id}"
        );
        let mut buffer = ParamInfoBuffer::new();
        let info = params
            .get_info(&plugin.plugin_handle(), 0, &mut buffer)
            .unwrap();
        assert_eq!(info.id.get(), 0);
    }
}

#[test]
fn seq_starts_off_in_a_new_instance() {
    let mut plugin = drums();
    let handle = plugin.plugin_handle();
    let params: PluginParams = handle.get_extension().unwrap();
    let seq = params.get_value(
        &plugin.plugin_handle(),
        ClapId::new(host_id(DrumParamId::Seq)),
    );
    assert_eq!(seq, Some(0.0));
}

#[test]
fn steps_follow_the_host_from_bar_3_at_95_bpm() {
    let mut plugin = drums();
    with_pattern(&mut plugin, &[0, 4, 8, 12]);
    let mut running = Running::start(plugin);
    let fpb = SAMPLE_RATE * 60.0 / 95.0;
    let mut position = 8.0;
    let mut blocks = Vec::new();
    for _ in 0..(4.0 * fpb / BLOCK as f64) as usize + 2 {
        blocks.push(running.process(&EventBuffer::new(), Some(&transport(95.0, position, true))));
        position += BLOCK as f64 / fpb;
    }
    let found = onsets(&blocks);
    assert_eq!(found.len(), 5, "4 negras + el compás siguiente: {found:?}");
    for (beat, onset) in found.iter().enumerate() {
        let expected = (beat as f64 * fpb - 1e-9).ceil() as usize;
        // El RIM empieza en fase 0: la primera muestra audible es la siguiente.
        assert!(
            onset.abs_diff(expected) <= 1,
            "negra {beat}: {onset} ≠ {expected}"
        );
    }
    running.stop();
}

#[test]
fn stopped_transport_or_seq_off_silences_the_sequencer_but_not_midi() {
    let mut plugin = drums();
    with_pattern(&mut plugin, &[0, 4, 8, 12]);
    let mut running = Running::start(plugin);
    let stopped = transport(120.0, 0.0, false);
    assert!(peak(&running.process(&EventBuffer::new(), Some(&stopped))) < 1e-6);
    let kick = events(&[note_on(0, 36)]);
    assert!(
        peak(&running.process(&kick, Some(&stopped))) > 0.01,
        "MIDI suena"
    );
    for _ in 0..200 {
        running.process(&EventBuffer::new(), Some(&stopped));
    }
    let off = events(&[set(DrumParamId::Seq, 0.0)]);
    let playing = transport(120.0, 0.0, true);
    assert!(
        peak(&running.process(&off, Some(&playing))) < 1e-6,
        "SEQ apagado"
    );
    running.stop();
}

#[test]
fn without_transport_the_own_clock_waits_for_play() {
    let mut plugin = drums();
    with_pattern(&mut plugin, &[0]);
    let mut running = Running::start(plugin);
    assert!(
        peak(&running.process(&EventBuffer::new(), None)) < 1e-6,
        "sin PLAY"
    );
    running.stop();
}

#[test]
fn note_13_switches_to_pattern_2_on_the_next_bar() {
    let mut plugin = drums();
    with_patterns(&mut plugin, &[], &[0]);
    let mut running = Running::start(plugin);
    let fpb = SAMPLE_RATE * 60.0 / 120.0;
    let mut position = 0.0;
    let mut pattern_note_sent = false;
    let mut blocks = Vec::new();
    while position < 8.0 {
        let input = if !pattern_note_sent && position > 1.0 {
            pattern_note_sent = true;
            events(&[note_on(0, 13)])
        } else {
            EventBuffer::new()
        };
        blocks.push(running.process(&input, Some(&transport(120.0, position, true))));
        position += BLOCK as f64 / fpb;
    }
    let found = onsets(&blocks);
    // Patrón 1 vacío; la nota 13 (a mitad del compás 1) no suena y deja el patrón 2 en espera:
    // su paso 1 suena al empezar el compás 2 (negra 4) y otra vez en el compás 3 (negra 8).
    let bar_2 = (4.0 * fpb) as usize;
    assert_eq!(
        found.first().map(|f| f.abs_diff(bar_2) <= 1),
        Some(true),
        "{found:?}"
    );
    assert_eq!(
        found.len(),
        1,
        "solo el compás 2 dentro de 8 negras: {found:?}"
    );
    running.stop();
}

#[test]
fn state_round_trips_and_invalid_states_change_nothing() {
    let mut saved = drums();
    with_pattern(&mut saved, &[3, 7]);
    let handle = saved.plugin_handle();
    let state: PluginState = handle.get_extension().unwrap();
    let mut bytes = Vec::new();
    state.save(&saved.plugin_handle(), &mut bytes).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(text.contains("sinte-drums-kit") && text.contains("...x...x........"));

    let mut loaded = drums();
    let handle = loaded.plugin_handle();
    let loaded_state: PluginState = handle.get_extension().unwrap();
    loaded_state
        .load(&loaded.plugin_handle(), &mut bytes.as_slice())
        .unwrap();
    let mut again = Vec::new();
    loaded_state
        .save(&loaded.plugin_handle(), &mut again)
        .unwrap();
    assert_eq!(again, bytes);

    let sinte_state = br#"{"format":"sinte-preset","version":1,"params":{}}"#;
    let huge = vec![b' '; 70_000];
    for bad in [&sinte_state[..], &huge[..], b"basura"] {
        assert!(
            loaded_state
                .load(&loaded.plugin_handle(), &mut &bad[..])
                .is_err()
        );
    }
    let mut after = Vec::new();
    loaded_state
        .save(&loaded.plugin_handle(), &mut after)
        .unwrap();
    assert_eq!(after, bytes);
}
