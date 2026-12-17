use super::*;
use crate::constants::STUDIO_MAX_TRACKS;
use crate::drums::DrumParamId;
use crate::metrics::EngineMetrics;
use crate::params::ParamId;
use crate::sampler::SampleBuffer;
use crate::studio::arrangement::{Arrangement, Clip, ClipNote};
use crate::studio::recorder::{RecorderConsumer, recorder_channel};
use crate::studio::song::{SongSender, compile, song_channel};

const SR: u32 = 48_000;
/// Frames por negra a 120 BPM y 48 kHz.
const BEAT: usize = 24_000;

fn sr() -> SampleRate {
    SampleRate::for_render(SR).unwrap()
}

fn t(i: usize) -> TrackIndex {
    TrackIndex::new(i).unwrap()
}

fn n(v: u8) -> Note {
    Note::new(v).unwrap()
}

struct Rig {
    shared: Arc<StudioShared>,
    songs: SongSender,
    recorder: RecorderConsumer,
    engine: StudioEngine,
}

fn rig(kinds: &[(usize, TrackKind)]) -> Rig {
    let metrics = Arc::new(EngineMetrics::new());
    let shared = Arc::new(StudioShared::new(Arc::clone(&metrics)));
    for (i, kind) in kinds {
        shared.slot(t(*i)).set_kind(Some(*kind));
        // Sinte con una sierra sostenida: suena mientras la nota está pulsada.
        shared
            .slot(t(*i))
            .synth
            .set(ParamId::Waveform, 4.0)
            .unwrap();
    }
    let (songs, receiver) = song_channel();
    let (producer, recorder) = recorder_channel(metrics);
    let engine = StudioEngine::new(sr(), 1, Arc::clone(&shared), receiver, Some(producer));
    Rig {
        shared,
        songs,
        recorder,
        engine,
    }
}

impl Rig {
    fn render(&mut self, frames: usize) -> Vec<StereoFrame> {
        let mut out = vec![StereoFrame::SILENCE; frames];
        for chunk in out.chunks_mut(512) {
            self.engine.set_params(&self.shared.snapshot());
            self.engine.render(chunk);
        }
        out
    }

    fn song(&mut self, clips: Vec<Clip>) {
        let mut a = Arrangement::new();
        for clip in clips {
            a.add(clip).unwrap();
        }
        self.songs.send(compile(&a)).unwrap();
    }

    fn messages(&mut self) -> Vec<RecorderMessage> {
        std::iter::from_fn(|| self.recorder.pop()).collect()
    }
}

fn loud(frames: &[StereoFrame]) -> bool {
    frames.iter().any(|f| f.l.abs() > 1e-3 || f.r.abs() > 1e-3)
}

fn first_sound(frames: &[StereoFrame]) -> Option<usize> {
    frames.iter().position(|f| f.l != 0.0 || f.r != 0.0)
}

fn note_clip(track: usize, offset: u64, length: u64, value: u8) -> Clip {
    let note = ClipNote {
        offset,
        length,
        note: n(value),
        velocity: 100,
    };
    Clip::new(t(track), 0, TICKS_PER_BAR, vec![note]).unwrap()
}

#[test]
fn empty_studio_is_silent() {
    let mut r = rig(&[]);
    r.shared.request_play(true);
    assert!(!loud(&r.render(4_800)));
}

#[test]
fn live_input_goes_only_to_the_selected_track() {
    let mut r = rig(&[(0, TrackKind::Sinte), (1, TrackKind::Sinte)]);
    r.engine.handle_event(NoteEvent::note_on(n(48), 100));
    assert!(!loud(&r.render(2_400)), "sin pista seleccionada no suena");
    r.shared.select(Some(t(1)));
    r.engine.set_params(&r.shared.snapshot());
    r.engine.handle_event(NoteEvent::note_on(n(48), 100));
    assert!(loud(&r.render(2_400)));
    assert!(r.engine.slots[1].synth.is_active());
    assert!(!r.engine.slots[0].synth.is_active());
}

#[test]
fn changing_the_selection_releases_live_notes() {
    let mut r = rig(&[(0, TrackKind::Sinte), (1, TrackKind::Sinte)]);
    r.shared.select(Some(t(0)));
    r.engine.set_params(&r.shared.snapshot());
    r.engine.handle_event(NoteEvent::note_on(n(48), 100));
    r.render(2_400);
    r.shared.select(Some(t(1)));
    r.render(48_000);
    assert!(
        !r.engine.slots[0].synth.is_active(),
        "la nota no queda colgada"
    );
}

#[test]
fn song_notes_start_on_their_exact_frame() {
    // Referencia: el motor de Sinte solo, con la nota en el frame 0.
    let mut reference = Engine::new(sr(), 1);
    let store = crate::param_store::ParamStore::new();
    store.set(ParamId::Waveform, 4.0).unwrap();
    reference.set_params_immediate(&store.snapshot());
    reference.handle_event(NoteEvent::note_on(n(57), 100));
    let mut direct = vec![StereoFrame::SILENCE; 256];
    reference.render(&mut direct);
    let onset = first_sound(&direct).unwrap();

    let mut r = rig(&[(2, TrackKind::Sinte)]);
    r.song(vec![note_clip(2, 960, 960, 57)]);
    r.shared.request_play(true);
    let out = r.render(2 * BEAT);
    assert_eq!(first_sound(&out), Some(BEAT + onset));
}

#[test]
fn drum_hits_start_on_their_exact_frame_at_any_tempo() {
    for bpm in [97.0_f32, 120.0, 173.0] {
        let mut r = rig(&[(0, TrackKind::Drums)]);
        r.shared.params.set(StudioParamId::TEMPO, bpm).unwrap();
        r.engine.set_params_immediate(&r.shared.snapshot());
        r.song(vec![note_clip(0, 1_440, 10, 36)]);
        r.shared.request_play(true);
        let out = r.render(3 * 48_000);
        let fpb = f64::from(SR) * 60.0 / f64::from(bpm);
        let expected = crate::drums::sequencer::frames_until_ceil(1.5, fpb);
        let onset = first_sound(&out).unwrap() as u64;
        assert!(
            onset >= expected && onset <= expected + 1,
            "{bpm} BPM: {onset} vs {expected}"
        );
    }
}

#[test]
fn stopping_releases_song_notes() {
    let mut r = rig(&[(0, TrackKind::Sinte)]);
    r.song(vec![note_clip(0, 0, 3_000, 45)]);
    r.shared.request_play(true);
    r.render(4_800);
    assert!(r.engine.slots[0].synth.is_active());
    r.shared.request_play(false);
    r.render(48_000);
    assert!(!r.engine.slots[0].synth.is_active());
    assert!(!r.engine.is_playing());
}

#[test]
fn replacing_the_song_releases_its_notes() {
    let mut r = rig(&[(0, TrackKind::Sinte)]);
    r.song(vec![note_clip(0, 0, 3_000, 45)]);
    r.shared.request_play(true);
    r.render(4_800);
    r.song(vec![]);
    r.render(48_000);
    assert!(!r.engine.slots[0].synth.is_active(), "sin notas colgadas");
    assert!(r.engine.is_playing(), "la reproducción sigue");
}

#[test]
fn recording_publishes_the_take() {
    let mut r = rig(&[(3, TrackKind::Drums)]);
    r.shared.select(Some(t(3)));
    r.shared.request_play(true);
    r.shared.request_record(true);
    r.render(512);
    assert!(r.engine.is_recording());
    r.render(BEAT - 512);
    r.engine.handle_event(NoteEvent::note_on(n(36), 110));
    r.render(512);
    r.shared.request_record(false);
    r.render(512);
    let messages = r.messages();
    assert_eq!(
        messages.first(),
        Some(&RecorderMessage::Started {
            track: t(3),
            tick: 0
        })
    );
    assert_eq!(
        messages.get(1),
        Some(&RecorderMessage::Note {
            tick: 960,
            event: NoteEvent::note_on(n(36), 110)
        })
    );
    assert!(matches!(messages.get(2), Some(RecorderMessage::Stopped { tick }) if *tick > 960));
    assert!(r.shared.is_playing() && !r.shared.is_recording());
}

#[test]
fn record_without_a_selected_track_does_nothing() {
    let mut r = rig(&[(0, TrackKind::Sinte)]);
    r.shared.request_play(true);
    r.shared.request_record(true);
    r.render(512);
    assert!(!r.engine.is_recording());
    assert_eq!(r.messages(), Vec::new());
}

#[test]
fn mute_and_solo_shape_the_mix() {
    let mut r = rig(&[(0, TrackKind::Sinte), (1, TrackKind::Sinte)]);
    r.song(vec![note_clip(0, 0, 3_000, 45)]);
    r.shared.request_play(true);
    assert!(loud(&r.render(4_800)));
    r.shared.params.set(StudioParamId::mute(t(0)), 1.0).unwrap();
    r.render(4_800);
    assert!(!loud(&r.render(2_400)), "MUTE calla la pista");
    r.shared.params.set(StudioParamId::mute(t(0)), 0.0).unwrap();
    r.shared.params.set(StudioParamId::solo(t(1)), 1.0).unwrap();
    r.render(4_800);
    assert!(!loud(&r.render(2_400)), "SOLO en otra pista la calla");
}

#[test]
fn volume_changes_are_smoothed() {
    let mut r = rig(&[(0, TrackKind::Sinte)]);
    r.shared.select(Some(t(0)));
    r.engine.set_params(&r.shared.snapshot());
    r.engine.handle_event(NoteEvent::note_on(n(45), 100));
    r.render(9_600);
    r.shared
        .params
        .set(StudioParamId::volume(t(0)), 0.0)
        .unwrap();
    let out = r.render(48);
    assert!(loud(&out), "no salta a 0 de golpe");
    assert!(!loud(&r.render(9_600)[4_800..]));
}

#[test]
fn output_is_limited() {
    let kinds: Vec<_> = (0..STUDIO_MAX_TRACKS)
        .map(|i| (i, TrackKind::Sinte))
        .collect();
    let mut r = rig(&kinds);
    for track in TrackIndex::all() {
        r.shared
            .params
            .set(StudioParamId::volume(track), 2.0)
            .unwrap();
    }
    r.shared
        .params
        .set(StudioParamId::MASTER_VOLUME, 2.0)
        .unwrap();
    let clips = (0..STUDIO_MAX_TRACKS)
        .map(|i| note_clip(i, 0, 3_840, 40))
        .collect();
    r.song(clips);
    r.shared.request_play(true);
    let out = r.render(48_000);
    assert!(loud(&out));
    assert!(out.iter().all(|f| f.l.abs() <= 1.0 && f.r.abs() <= 1.0));
}

#[test]
fn metronome_clicks_only_when_enabled() {
    let mut r = rig(&[]);
    r.shared.params.set(StudioParamId::METRONOME, 1.0).unwrap();
    r.shared.request_play(true);
    let out = r.render(BEAT + 2_000);
    assert_eq!(
        first_sound(&out),
        Some(1),
        "el clic arranca en el frame 0 (seno en 0)"
    );
    assert!(loud(&out[BEAT..BEAT + 500]));
    let mut quiet = rig(&[]);
    quiet.engine.set_metronome_enabled(false);
    quiet
        .shared
        .params
        .set(StudioParamId::METRONOME, 1.0)
        .unwrap();
    quiet.shared.request_play(true);
    assert!(!loud(&quiet.render(BEAT + 2_000)));
}

#[test]
fn locate_moves_the_cursor_and_skips_earlier_notes() {
    let mut r = rig(&[(0, TrackKind::Sinte)]);
    r.song(vec![note_clip(0, 0, 100, 45)]);
    r.shared.request_locate(TICKS_PER_BAR);
    r.shared.request_play(true);
    let out = r.render(4_800);
    assert!(!loud(&out));
    assert!(r.shared.position() >= TICKS_PER_BAR);
}

#[test]
fn drum_sequencer_follows_the_studio_transport() {
    let mut r = rig(&[(0, TrackKind::Drums)]);
    let drums = Arc::clone(&r.shared.slot(t(0)).drums);
    drums.params.set(DrumParamId::Seq, 1.0).unwrap();
    let p0 = crate::drums::PatternIndex::new(0).unwrap();
    drums.bank.set_step(
        p0,
        crate::drums::Track::Kick,
        crate::drums::StepIndex::new(4).unwrap(),
        crate::drums::Step::Normal,
    );
    assert!(!loud(&r.render(BEAT * 2)), "parado no dispara");
    r.shared.request_play(true);
    let out = r.render(BEAT * 2);
    let onset = first_sound(&out).unwrap();
    assert!(
        (BEAT..BEAT + 2).contains(&onset),
        "paso 5 = negra 2: {onset}"
    );
}

#[test]
fn changing_a_track_kind_silences_the_old_engine() {
    let mut r = rig(&[(0, TrackKind::Sinte)]);
    r.shared.select(Some(t(0)));
    r.engine.set_params(&r.shared.snapshot());
    r.engine.handle_event(NoteEvent::note_on(n(45), 100));
    r.render(2_400);
    r.shared.slot(t(0)).set_kind(Some(TrackKind::Drums));
    r.render(2_400);
    // De vuelta a SINTE, la nota se soltó al cambiar: solo queda acabar su release.
    r.shared.slot(t(0)).set_kind(Some(TrackKind::Sinte));
    r.render(48_000);
    assert!(!r.engine.slots[0].synth.is_active());
    r.shared.slot(t(0)).set_kind(None);
    assert!(!loud(&r.render(2_400)));
}

#[test]
fn automation_drives_parameters_unless_the_user_is_dragging() {
    use crate::studio::automation::{AutoPoint, AutoTarget};
    let mut r = rig(&[(0, TrackKind::Sinte)]);
    let cutoff = AutoTarget::Synth(ParamId::Cutoff);
    let mut a = Arrangement::new();
    let points = [
        AutoPoint {
            tick: 0,
            value: 200.0,
        },
        AutoPoint {
            tick: 960,
            value: 2_200.0,
        },
    ];
    a.write_automation(t(0), cutoff, &points).unwrap();
    a.write_automation(
        t(0),
        AutoTarget::Pan,
        &[AutoPoint {
            tick: 0,
            value: -1.0,
        }],
    )
    .unwrap();
    r.songs.send(compile(&a)).unwrap();
    r.shared.request_play(true);
    r.render(BEAT / 2);
    let mid = r.shared.slot(t(0)).synth.get(ParamId::Cutoff);
    assert!(
        (1_100.0..1_300.0).contains(&mid),
        "a media negra ≈ 1200 Hz: {mid}"
    );
    assert!((r.shared.params.get(StudioParamId::pan(t(0))) + 1.0).abs() < 1e-6);
    r.shared.slot(t(0)).synth.begin_edit(ParamId::Cutoff);
    r.shared
        .slot(t(0))
        .synth
        .set(ParamId::Cutoff, 5_000.0)
        .unwrap();
    r.render(BEAT);
    assert!(
        (r.shared.slot(t(0)).synth.get(ParamId::Cutoff) - 5_000.0).abs() < 1e-3,
        "manda el usuario"
    );
}

#[test]
fn stopped_transport_leaves_parameters_alone() {
    use crate::studio::automation::{AutoPoint, AutoTarget};
    let mut r = rig(&[(0, TrackKind::Sinte)]);
    let mut a = Arrangement::new();
    a.write_automation(
        t(0),
        AutoTarget::Volume,
        &[AutoPoint {
            tick: 0,
            value: 0.0,
        }],
    )
    .unwrap();
    r.songs.send(compile(&a)).unwrap();
    r.render(4_800);
    assert!((r.shared.params.get(StudioParamId::volume(t(0))) - 1.0).abs() < 1e-6);
}

#[test]
fn peaks_and_voices_are_published_per_track() {
    let mut r = rig(&[(5, TrackKind::Sinte)]);
    r.song(vec![note_clip(5, 0, 3_000, 45)]);
    r.shared.request_play(true);
    r.render(4_800);
    let (l, rr) = r.shared.slot(t(5)).take_peak();
    assert!(l > 0.0 && rr > 0.0);
    assert_eq!(r.shared.slot(t(5)).metrics.snapshot().active_voices, 1);
    assert_eq!(r.shared.slot(t(0)).take_peak(), (0.0, 0.0));
}

// --- Pistas SAMPLER (spec 014, T064) ---

/// Sample mono de 1 s con un seno de 440 Hz.
fn sine_sample() -> Arc<SampleBuffer> {
    let data: Vec<f32> = (0..48_000_u32)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f32 / 48_000.0;
            (std::f32::consts::TAU * 440.0 * t).sin() * 0.5
        })
        .collect();
    Arc::new(SampleBuffer::new(crate::sampler::Channels::Mono, 48_000, data.into()).unwrap())
}

#[test]
fn a_sampler_slot_plays_its_sample_from_the_song() {
    let mut r = rig(&[(3, TrackKind::Sampler)]);
    r.engine.set_sample_immediate(t(3), Some(sine_sample()), 7);
    r.song(vec![note_clip(3, 0, 3_000, 69)]);
    r.shared.request_play(true);
    let out = r.render(4_800);
    // El seno empieza en 0: la primera muestra audible es la siguiente.
    assert!(
        first_sound(&out).is_some_and(|f| f <= 1),
        "la nota empieza en su frame"
    );
    assert!(loud(&out));
    assert_eq!(r.shared.slot(t(3)).sampler.active_sample_id(), 7);
}

#[test]
fn a_sampler_slot_without_sample_is_silent() {
    let mut r = rig(&[(0, TrackKind::Sampler)]);
    r.song(vec![note_clip(0, 0, 3_000, 69)]);
    r.shared.request_play(true);
    assert!(!loud(&r.render(4_800)));
}

#[test]
fn sampler_slots_follow_mute_solo_level_and_pan() {
    let mut r = rig(&[(0, TrackKind::Sampler), (1, TrackKind::Sinte)]);
    r.engine.set_sample_immediate(t(0), Some(sine_sample()), 1);
    r.song(vec![note_clip(0, 0, 3_000, 69)]);
    r.shared.request_play(true);
    assert!(loud(&r.render(4_800)));
    r.shared.params.set(StudioParamId::mute(t(0)), 1.0).unwrap();
    r.render(4_800);
    assert!(!loud(&r.render(2_400)), "MUTE calla la pista");
    r.shared.params.set(StudioParamId::mute(t(0)), 0.0).unwrap();
    r.shared.params.set(StudioParamId::solo(t(1)), 1.0).unwrap();
    r.render(4_800);
    assert!(!loud(&r.render(2_400)), "SOLO en otra pista la calla");
    r.shared.params.set(StudioParamId::solo(t(1)), 0.0).unwrap();
    r.shared.params.set(StudioParamId::pan(t(0)), -1.0).unwrap();
    r.render(4_800);
    let left = r.render(2_400);
    assert!(left.iter().any(|f| f.l.abs() > 1e-3));
    assert!(left.iter().all(|f| f.r.abs() < 1e-4), "PAN a la izquierda");
    r.shared
        .params
        .set(StudioParamId::volume(t(0)), 0.0)
        .unwrap();
    r.render(4_800);
    assert!(!loud(&r.render(2_400)), "LEVEL a 0");
}

#[test]
fn a_sample_swap_between_blocks_reaches_the_slot_and_retires_off_the_audio() {
    let mut r = rig(&[(2, TrackKind::Sampler)]);
    let mut link = r.engine.take_sample_link(t(2)).unwrap();
    assert!(
        r.engine.take_sample_link(t(2)).is_none(),
        "se entrega una vez"
    );
    let first = sine_sample();
    link.swaps
        .push(crate::sampler::SampleSwap {
            buffer: Some(Arc::clone(&first)),
            id: 1,
        })
        .unwrap();
    r.render(512);
    assert_eq!(r.shared.slot(t(2)).sampler.active_sample_id(), 1);
    link.swaps
        .push(crate::sampler::SampleSwap {
            buffer: Some(sine_sample()),
            id: 2,
        })
        .unwrap();
    r.render(512);
    r.render(512);
    assert_eq!(r.shared.slot(t(2)).sampler.active_sample_id(), 2);
    let retired = link.retired.pop().unwrap();
    assert!(
        Arc::ptr_eq(&retired, &first),
        "el anterior vuelve por la cola de retiro"
    );
}

#[test]
fn sampler_parameters_follow_the_slot_store() {
    let mut r = rig(&[(0, TrackKind::Sampler)]);
    r.engine.set_sample_immediate(t(0), Some(sine_sample()), 1);
    r.shared
        .slot(t(0))
        .sampler
        .params
        .set(crate::sampler::SamplerParamId::Volume, 0.0)
        .unwrap();
    r.engine.set_params_immediate(&r.shared.snapshot());
    r.song(vec![note_clip(0, 0, 3_000, 69)]);
    r.shared.request_play(true);
    assert!(!loud(&r.render(4_800)), "VOLUME del sampler a 0");
}

// --- Pistas VOZ (spec 022, T048) ---

fn voice_clip(track: usize, notes: &[(u64, u64, u8)], lyric: &str) -> Clip {
    let notes = notes
        .iter()
        .map(|&(offset, length, value)| ClipNote {
            offset,
            length,
            note: n(value),
            velocity: 100,
        })
        .collect();
    Clip::new(t(track), 0, TICKS_PER_BAR, notes)
        .unwrap()
        .with_lyric(Some(crate::singer::Lyric::parse(lyric).unwrap()))
}

#[test]
fn the_voice_consonant_starts_before_the_note() {
    // «sa» en la negra 2 (frame 24 000 a 120 BPM): la /s/ suena antes.
    let mut r = rig(&[(0, TrackKind::Singer)]);
    r.song(vec![voice_clip(0, &[(960, 960, 60)], "sa")]);
    r.shared.request_play(true);
    let out = r.render(2 * BEAT);
    let start = first_sound(&out).unwrap();
    assert!(start < BEAT && start > BEAT - 12_000, "empieza en {start}");
    assert!(loud(&out[BEAT..BEAT + 4_800]));
}

#[test]
fn stopping_and_locating_leave_no_voice_hanging() {
    let mut r = rig(&[(0, TrackKind::Singer)]);
    r.song(vec![voice_clip(
        0,
        &[(0, 3_000, 60), (3_000, 840, 64)],
        "la le",
    )]);
    r.shared.request_play(true);
    r.render(BEAT);
    assert_eq!(r.engine.slots[0].singer.active_voices(), 1);
    r.shared.request_play(false);
    r.render(BEAT);
    assert!(
        !r.engine.slots[0].singer.is_ringing(),
        "parar suelta la voz"
    );
    r.shared.request_play(true);
    r.render(BEAT / 2);
    r.shared.request_locate(3_500);
    r.render(BEAT);
    r.shared.request_play(false);
    r.render(2 * BEAT);
    assert!(
        !r.engine.slots[0].singer.is_ringing(),
        "ir a otra posición no deja notas"
    );
}

#[test]
fn a_tempo_change_rebuilds_the_agenda() {
    let mut r = rig(&[(0, TrackKind::Singer)]);
    r.song(vec![voice_clip(
        0,
        &[(0, 1_000, 60), (1_920, 1_000, 62)],
        "la le",
    )]);
    r.shared.request_play(true);
    r.render(BEAT / 2);
    r.shared.params.set(StudioParamId::TEMPO, 90.0).unwrap();
    let out = r.render(4 * BEAT);
    assert!(loud(&out[2 * BEAT..3 * BEAT]), "la segunda nota suena");
    r.shared.request_play(false);
    r.render(2 * BEAT);
    assert!(!r.engine.slots[0].singer.is_ringing());
}

#[test]
fn voice_tracks_do_not_depend_on_the_block_size() {
    let make = || {
        let mut r = rig(&[(0, TrackKind::Singer), (1, TrackKind::Sinte)]);
        r.song(vec![
            voice_clip(
                0,
                &[(0, 400, 60), (480, 480, 64), (960, 1_200, 62)],
                "can-ta y",
            ),
            note_clip(1, 0, 1_920, 48),
        ]);
        r.shared.request_play(true);
        r
    };
    let reference = {
        let mut r = make();
        r.render(2 * BEAT)
    };
    for block in [1, 64, 333, 4_096] {
        let mut r = make();
        let mut out = vec![StereoFrame::SILENCE; 2 * BEAT];
        for chunk in out.chunks_mut(block) {
            r.engine.set_params(&r.shared.snapshot());
            r.engine.render(chunk);
        }
        assert_eq!(out, reference, "bloques de {block}");
    }
}
