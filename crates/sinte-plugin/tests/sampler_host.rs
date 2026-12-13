//! Tests de contrato de «Sinte Sampler» con un anfitrión CLAP real en proceso (`clack-host`):
//! los seis puntos de `specs/014-sinte-sampler/contracts/plugin.md` (T059).
//!
//! Punto 6 (sin reservas ni locks en `process`): el repositorio no tiene contador de reservas
//! (un `GlobalAlloc` de prueba exige `unsafe`, Principio III; ver `wav_corpus.rs`). Se
//! comprueba lo observable: con 50 swaps pedidos durante el render el proceso no falla, la
//! salida sigue acotada y el último sample suena. Que el audio nunca suelte un sample lo
//! cubren los tests del motor y del cargador (cola de retiro, `retired_samples_are_released_by_the_loader`).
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
use clack_host::events::event_types::{NoteOffEvent, NoteOnEvent};
use clack_host::prelude::*;
use clack_host::utils::ClapId;
use sinte_core::ParamId;
use sinte_core::drums::DrumParamId;
use sinte_core::sampler::SamplerParamId;
use sinte_plugin::entry::SinteEntry;
use sinte_plugin::params::to_host;
use sinte_plugin::sampler::params::host_id;
use sinte_plugin::{
    DRUMS_PLUGIN_ID, DRUMS_PLUGIN_NAME, PLUGIN_ID, PLUGIN_NAME, SAMPLER_PLUGIN_ID,
    SAMPLER_PLUGIN_NAME,
};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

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

fn sampler() -> PluginInstance<TestHost> {
    instance_of(SAMPLER_PLUGIN_ID)
}

/// WAV mono de 16 bits a 48 kHz con un seno de `hz` durante `seconds`.
fn sine_wav(dir: &Path, name: &str, hz: f64, seconds: f64) -> PathBuf {
    let path = dir.join(name);
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&path, spec).unwrap();
    for i in 0..(48_000.0 * seconds) as u32 {
        let t = f64::from(i) / 48_000.0;
        w.write_sample(((std::f64::consts::TAU * hz * t).sin() * 16_000.0) as i16)
            .unwrap();
    }
    w.finalize().unwrap();
    path
}

/// Estado del plugin: preset con el sample `path` y los parámetros `params` (JSON).
fn state_with(path: &Path, params: &str) -> String {
    let path = serde_json::to_string(path.to_str().unwrap()).unwrap();
    format!(
        r#"{{"format":"sinte-sampler-preset","version":1,"name":"t","params":{{{params}}},"sample":{{"path":{path}}}}}"#
    )
}

fn load_state(plugin: &mut PluginInstance<TestHost>, state: &[u8]) -> Result<(), ()> {
    let handle = plugin.plugin_handle();
    let ext: PluginState = handle.get_extension().unwrap();
    ext.load(&plugin.plugin_handle(), &mut &state[..])
        .map_err(|_| ())
}

fn save_state(plugin: &mut PluginInstance<TestHost>) -> Vec<u8> {
    let handle = plugin.plugin_handle();
    let ext: PluginState = handle.get_extension().unwrap();
    let mut bytes = Vec::new();
    ext.save(&plugin.plugin_handle(), &mut bytes).unwrap();
    bytes
}

fn param(plugin: &mut PluginInstance<TestHost>, id: SamplerParamId) -> f64 {
    let handle = plugin.plugin_handle();
    let params: PluginParams = handle.get_extension().unwrap();
    params
        .get_value(&plugin.plugin_handle(), ClapId::new(host_id(id)))
        .unwrap()
}

fn note_on(key: u16) -> NoteOnEvent {
    NoteOnEvent::new(0, Pckn::new(0u16, 0u16, key, 0u32), 0.8)
}

fn note_off(key: u16) -> NoteOffEvent {
    NoteOffEvent::new(0, Pckn::new(0u16, 0u16, key, 0u32), 0.0)
}

struct Running {
    plugin: PluginInstance<TestHost>,
    audio: Option<StartedPluginAudioProcessor<TestHost>>,
    ports: AudioPorts,
}

impl Running {
    fn start(mut plugin: PluginInstance<TestHost>, sample_rate: f64) -> Self {
        let config = PluginAudioConfiguration {
            sample_rate,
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

    /// Procesa un bloque con `input`; devuelve los dos canales intercalados (L, R).
    fn process<E: AsRef<UnknownEvent>>(&mut self, input: &[E]) -> Vec<f32> {
        let mut buffer = EventBuffer::new();
        for event in input {
            buffer.push(event);
        }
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
                &buffer.as_input(),
                &mut events.as_output(),
                None,
                None,
            )
            .unwrap();
        let [left, right] = channels;
        left.into_iter()
            .zip(right)
            .flat_map(|(l, r)| [l, r])
            .collect()
    }

    fn quiet(&mut self) -> Vec<f32> {
        self.process::<NoteOnEvent>(&[])
    }

    /// Toca `key` durante `blocks` bloques y devuelve el canal izquierdo.
    fn play(&mut self, key: u16, blocks: usize) -> Vec<f32> {
        let mut left = Vec::new();
        for b in 0..blocks {
            let block = if b == 0 {
                self.process(&[note_on(key)])
            } else {
                self.quiet()
            };
            left.extend(block.iter().step_by(2));
        }
        self.process(&[note_off(key)]);
        left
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

/// Frecuencia por cruces por cero ascendentes (interpolados), saltando el ataque.
fn frequency(samples: &[f32], sample_rate: f64) -> f64 {
    let s = &samples[samples.len() / 4..];
    let mut crossings = Vec::new();
    for i in 1..s.len() {
        let (a, b) = (f64::from(s[i - 1]), f64::from(s[i]));
        if a < 0.0 && b >= 0.0 {
            crossings.push((i - 1) as f64 + a / (a - b));
        }
    }
    let periods = (crossings.len() - 1) as f64;
    sample_rate * periods / (crossings[crossings.len() - 1] - crossings[0])
}

fn cents(a: f64, b: f64) -> f64 {
    1200.0 * (a / b).log2()
}

#[test]
fn the_factory_lists_three_plugins_and_keeps_the_others_intact() {
    let entry = entry();
    let factory = entry.get_plugin_factory().unwrap();
    let descriptors: Vec<_> = factory.plugin_descriptors().collect();
    let ids: Vec<_> = descriptors
        .iter()
        .map(|d| d.id().unwrap().to_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids, [PLUGIN_ID, DRUMS_PLUGIN_ID, SAMPLER_PLUGIN_ID]);
    let names: Vec<_> = descriptors
        .iter()
        .map(|d| d.name().unwrap().to_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, [PLUGIN_NAME, DRUMS_PLUGIN_NAME, SAMPLER_PLUGIN_NAME]);
    let features: Vec<_> = descriptors[2]
        .features()
        .map(|f| f.to_str().unwrap().to_owned())
        .collect();
    assert_eq!(features, ["instrument", "sampler", "stereo"]);
    for (id, count) in [
        (PLUGIN_ID, ParamId::COUNT),
        (DRUMS_PLUGIN_ID, DrumParamId::COUNT),
        (SAMPLER_PLUGIN_ID, SamplerParamId::COUNT),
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
        for index in 0..count {
            let info = params
                .get_info(&plugin.plugin_handle(), index as u32, &mut buffer)
                .unwrap();
            assert_eq!(info.id.get() as usize, index, "{id}");
        }
    }
}

#[test]
fn note_72_over_root_60_is_an_octave_up_at_44_1_and_96_khz() {
    let dir = TempDir::new().unwrap();
    let wav = sine_wav(dir.path(), "1k.wav", 1_000.0, 2.0);
    let mut plugin = sampler();
    load_state(&mut plugin, state_with(&wav, r#""root":60"#).as_bytes()).unwrap();
    // Misma instancia: desactivar y reactivar a otra frecuencia reutiliza el sample cargado
    // (el anfitrión no vuelve a pedir el estado: no hay carga nueva).
    for rate in [44_100.0, 96_000.0] {
        let mut running = Running::start(plugin, rate);
        let left = running.play(72, 40);
        let hz = frequency(&left, rate);
        assert!(cents(hz, 2_000.0).abs() < 1.0, "{rate} Hz: {hz}");
        plugin = running.stop();
    }
}

#[test]
fn state_round_trip_renders_the_same_bytes() {
    let dir = TempDir::new().unwrap();
    let wav = sine_wav(dir.path(), "voz.wav", 330.0, 1.0);
    let mut first = sampler();
    let state = state_with(&wav, r#""mode":"loop","cutoff":2500,"release":40"#);
    load_state(&mut first, state.as_bytes()).unwrap();
    let saved = save_state(&mut first);
    assert!(
        String::from_utf8(saved.clone())
            .unwrap()
            .contains("voz.wav")
    );
    let mut second = sampler();
    load_state(&mut second, &saved).unwrap();
    assert_eq!(save_state(&mut second), saved);
    let render = |plugin| {
        let mut running = Running::start(plugin, 48_000.0);
        let out = running.play(64, 30);
        running.stop();
        out
    };
    let (a, b) = (render(first), render(second));
    assert!(peak(&a) > 0.05);
    assert_eq!(a, b);
}

#[test]
fn a_state_with_a_missing_file_applies_params_and_stays_silent() {
    let dir = TempDir::new().unwrap();
    let wav = sine_wav(dir.path(), "ok.wav", 440.0, 1.0);
    let mut plugin = sampler();
    load_state(&mut plugin, state_with(&wav, "").as_bytes()).unwrap();
    let gone = dir.path().join("borrado.wav");
    load_state(&mut plugin, state_with(&gone, r#""cutoff":800"#).as_bytes()).unwrap();
    let cutoff = param(&mut plugin, SamplerParamId::Cutoff);
    assert!((cutoff - to_host(SamplerParamId::Cutoff, 800.0)).abs() < 1e-9);
    let saved = String::from_utf8(save_state(&mut plugin)).unwrap();
    assert!(saved.contains("borrado.wav"), "la referencia se conserva");
    let mut running = Running::start(plugin, 48_000.0);
    assert!(peak(&running.play(60, 10)) < 1e-6, "silencio");
    running.stop();
}

#[test]
fn invalid_large_or_foreign_states_change_nothing() {
    let dir = TempDir::new().unwrap();
    let wav = sine_wav(dir.path(), "ok.wav", 440.0, 0.5);
    let mut plugin = sampler();
    load_state(&mut plugin, state_with(&wav, r#""cutoff":1200"#).as_bytes()).unwrap();
    let before = save_state(&mut plugin);
    let sinte = br#"{"format":"sinte-preset","version":1,"params":{}}"#.to_vec();
    let drums = br#"{"kit":{"format":"sinte-drums-kit","version":1,"params":{}},"seq":0}"#.to_vec();
    let mut huge = state_with(&wav, "").into_bytes();
    huge.extend(std::iter::repeat_n(b' ', 70_000));
    for bad in [sinte, drums, huge, b"basura".to_vec()] {
        assert!(load_state(&mut plugin, &bad).is_err());
        assert_eq!(save_state(&mut plugin), before);
    }
}

#[test]
fn fifty_swaps_during_the_render_keep_process_bounded() {
    let dir = TempDir::new().unwrap();
    let files: Vec<PathBuf> = (0..5)
        .map(|i| {
            sine_wav(
                dir.path(),
                &format!("s{i}.wav"),
                200.0 + 50.0 * f64::from(i),
                0.2,
            )
        })
        .collect();
    let mut plugin = sampler();
    load_state(
        &mut plugin,
        state_with(&files[0], r#""mode":"loop""#).as_bytes(),
    )
    .unwrap();
    let mut running = Running::start(plugin, 48_000.0);
    running.process(&[note_on(60), note_on(64), note_on(67)]);
    for i in 0..50 {
        // El estado se aplica en el hilo principal (load_now) mientras el audio procesa.
        let state = state_with(&files[i % files.len()], r#""mode":"loop""#);
        load_state(&mut running.plugin, state.as_bytes()).unwrap();
        for _ in 0..2 {
            let block = running.quiet();
            assert!(block.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        }
    }
    let last = running.play(72, 4);
    assert!(peak(&last) > 0.01, "el último sample suena");
    running.stop();
}
