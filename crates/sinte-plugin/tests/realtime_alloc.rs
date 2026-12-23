//! Principio I: el `process` de «Sinte» y «Sinte Drums» no reserva ni libera memoria, medido
//! desde un anfitrión CLAP real en proceso (`clack-host`). FR-808 y T077 de la spec 009.
//!
//! Binario propio: `allocation-counter` sustituye el asignador global (el plugin se enlaza como
//! `rlib`, así que también usa ese asignador). Solo se mide la llamada a `process`: los búferes
//! del anfitrión se preparan fuera.
#![allow(clippy::unwrap_used, clippy::cast_precision_loss)]

use allocation_counter::{AllocationInfo, measure};
use clack_extensions::state::PluginState;
use clack_host::events::event_types::{
    NoteOffEvent, NoteOnEvent, ParamValueEvent, TransportEvent, TransportFlags,
};
use clack_host::events::{EventFlags, EventHeader};
use clack_host::prelude::*;
use clack_host::utils::{BeatTime, ClapId, SecondsTime};
use sinte_core::drums::DrumParamId;
use sinte_core::{ParamId, ParamTable};
use sinte_plugin::drums::plugin::DrumsShared;
use sinte_plugin::entry::SinteEntry;
use sinte_plugin::params::to_host;
use sinte_plugin::plugin::SinteShared;
use sinte_plugin::{DRUMS_PLUGIN_ID, PLUGIN_ID};

const SAMPLE_RATE: f64 = 48_000.0;
const BLOCK: u32 = 512;
const BLOCKS: u32 = 200;
const TEMPO: f64 = 300.0;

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

fn instance_of(id: &str) -> PluginInstance<TestHost> {
    let entry = PluginEntry::load_from_clack::<SinteEntry>(c"/test/Sinte.clap").unwrap();
    let info = HostInfo::new("Test DAW", "sinte", "https://example.com", "1.0").unwrap();
    let id = std::ffi::CString::new(id).unwrap();
    PluginInstance::<TestHost>::new(|()| HostShared, |_| (), &entry, &id, &info).unwrap()
}

fn load_state(plugin: &mut PluginInstance<TestHost>, state: &str) {
    let handle = plugin.plugin_handle();
    let ext: PluginState = handle.get_extension().unwrap();
    ext.load(&plugin.plugin_handle(), &mut state.as_bytes())
        .unwrap();
}

fn transport(position: f64) -> TransportEvent {
    TransportEvent {
        header: EventHeader::new_core(0, EventFlags::empty()),
        flags: TransportFlags::HAS_TEMPO
            | TransportFlags::HAS_BEATS_TIMELINE
            | TransportFlags::IS_PLAYING,
        song_pos_beats: BeatTime::from_float(position),
        song_pos_seconds: SecondsTime::from_float(0.0),
        tempo: TEMPO,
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

fn note_on(time: u32, key: u16) -> NoteOnEvent {
    NoteOnEvent::new(time, Pckn::new(0u16, 0u16, key, 0u32), 0.8)
}

fn note_off(time: u32, key: u16) -> NoteOffEvent {
    NoteOffEvent::new(time, Pckn::new(0u16, 0u16, key, 0u32), 0.0)
}

fn automation(time: u32, id: u32, value: f64) -> ParamValueEvent {
    ParamValueEvent::new(time, ClapId::new(id), Pckn::match_all(), value)
}

/// Resultado de una sesión: reservas dentro de `process` y pico de la salida.
struct Session {
    allocations: AllocationInfo,
    peak: f32,
}

/// Procesa `BLOCKS` bloques con los eventos de `fill` en `channels` canales. A mitad de sesión
/// carga `state` y, desde el bloque 180, el anfitrión deja de dar transporte.
fn session(
    mut plugin: PluginInstance<TestHost>,
    channels: usize,
    state: &str,
    fill: impl Fn(u32, &mut EventBuffer),
) -> Session {
    let config = PluginAudioConfiguration {
        sample_rate: SAMPLE_RATE,
        min_frames_count: 1,
        max_frames_count: BLOCK,
    };
    let audio = plugin.activate(|_, ()| (), config).unwrap();
    let mut audio = audio.start_processing().unwrap();
    let mut ports = AudioPorts::with_capacity(channels, 1);
    let mut buffers = vec![vec![0.0_f32; BLOCK as usize]; channels];
    let mut notices = EventBuffer::new();
    let mut result = Session {
        allocations: AllocationInfo::default(),
        peak: 0.0,
    };
    for block in 0..BLOCKS {
        if block == BLOCKS / 2 {
            load_state(&mut plugin, state);
        }
        let mut input = EventBuffer::new();
        fill(block, &mut input);
        notices.clear();
        let position = f64::from(block * BLOCK) / SAMPLE_RATE * TEMPO / 60.0;
        let transport = (block < 180).then(|| transport(position));
        let mut output = ports.with_output_buffers([AudioPortBuffer {
            latency: 0,
            channels: AudioPortBufferType::f32_output_only(
                buffers.iter_mut().map(Vec::as_mut_slice),
            ),
        }]);
        let empty = InputAudioBuffers::empty();
        let (events_in, mut events_out) = (input.as_input(), notices.as_output());
        let mut status = None;
        result.allocations += measure(|| {
            status = Some(audio.process(
                &empty,
                &mut output,
                &events_in,
                &mut events_out,
                None,
                transport.as_ref(),
            ));
        });
        assert!(status.unwrap().is_ok());
        for x in buffers.iter().flatten() {
            result.peak = result.peak.max(x.abs());
        }
    }
    let audio = audio.stop_processing();
    plugin.deactivate(audio);
    result
}

fn assert_realtime(session: &Session) {
    assert!(session.peak > 0.01, "suena");
    assert_eq!(session.allocations, AllocationInfo::default());
}

/// Kit con las 8 pistas acentuadas en los 16 pasos del patrón 1.
fn full_kit(volume: f32) -> String {
    let rows = [r#""XXXXXXXXXXXXXXXX""#; 8].join(",");
    format!(
        r#"{{"kit":{{"format":"sinte-drums-kit","version":1,"params":{{"volume":{volume}}},"patterns":[[{rows}]]}},"seq":1}}"#
    )
}

fn drums_session(channels: usize) -> Session {
    let mut plugin = instance_of(DRUMS_PLUGIN_ID);
    load_state(&mut plugin, &full_kit(0.5));
    session(plugin, channels, &full_kit(0.7), |block, events| {
        let id = DrumParamId::Swing;
        let swing = if block % 2 == 0 { 0.5 } else { 0.6 };
        let id_raw = sinte_plugin::drums::params::host_id(id);
        // Las 128 notas pasan por aquí, a mitad de bloque para partir el render.
        events.push(&note_on(100, u16::try_from(block % 128).unwrap()));
        events.push(&automation(200, id_raw, to_host(id, swing)));
        events.push(&note_on(300, 36));
    })
}

#[test]
fn drums_process_never_allocates() {
    assert_realtime(&drums_session(2));
}

#[test]
fn drums_process_in_mono_never_allocates() {
    assert_realtime(&drums_session(1));
}

#[test]
fn sinte_process_never_allocates() {
    let plugin = instance_of(PLUGIN_ID);
    let state = r#"{"format":"sinte-preset","version":1,"name":"t","params":{"cutoff":900}}"#;
    let session = session(plugin, 2, state, |block, events| {
        // Más notas que voces: también se roban.
        let key = |b: u32| u16::try_from(36 + b % 48).unwrap();
        events.push(&note_on(100, key(block)));
        let id = ParamId::Cutoff;
        let cutoff = if block % 2 == 0 { 500.0 } else { 5_000.0 };
        let id_raw = sinte_plugin::params::host_id(id);
        events.push(&automation(200, id_raw, to_host(id, cutoff)));
        if let Some(old) = block.checked_sub(20) {
            events.push(&note_off(300, key(old)));
        }
    });
    assert_realtime(&session);
}

/// Los avisos de lo que se mueve en el panel salen al final de `process`. Sin ventana no hay
/// panel, así que se mide aquí el mismo `notify_host` con todos los parámetros cambiados.
#[test]
fn notifying_panel_changes_never_allocates() {
    // La cola es del anfitrión: capacidad de sobra para que no crezca al medir.
    let mut notices = EventBuffer::with_capacity(1 << 16);
    let drums = DrumsShared::new();
    for id in DrumParamId::all() {
        let (min, max) = (id.spec().min, id.spec().max);
        let value = if drums.drums.params.get(*id) > min {
            min
        } else {
            max
        };
        drums.drums.params.set(*id, value).unwrap();
    }
    let info = measure(|| drums.notify_host(&mut notices.as_output(), 0));
    // Inicio de gesto, valor y fin de gesto por parámetro.
    assert_eq!(notices.len() as usize, 3 * DrumParamId::COUNT);
    assert_eq!(info, AllocationInfo::default());

    notices.clear();
    let sinte = SinteShared::new();
    for id in ParamId::all() {
        let (min, max) = (id.spec().min, id.spec().max);
        let value = if sinte.params.get(*id) > min {
            min
        } else {
            max
        };
        sinte.params.set(*id, value).unwrap();
    }
    let info = measure(|| sinte.notify_host(&mut notices.as_output(), 0));
    assert_eq!(notices.len() as usize, 3 * ParamId::COUNT);
    assert_eq!(info, AllocationInfo::default());
}
