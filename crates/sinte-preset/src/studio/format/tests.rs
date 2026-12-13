use super::*;
use sinte_core::EngineMetrics;
use sinte_core::ParamId;
use sinte_core::constants::TICKS_PER_BAR;
use sinte_core::drums::{PatternIndex, Step, StepIndex, Track};
use std::sync::Arc;

fn t(i: usize) -> TrackIndex {
    TrackIndex::new(i).unwrap()
}

fn shared() -> StudioShared {
    StudioShared::new(Arc::new(EngineMetrics::new()))
}

fn note(offset: u64, value: u8) -> ClipNote {
    ClipNote {
        offset,
        length: 240,
        note: Note::new(value).unwrap(),
        velocity: 101,
    }
}

/// Estudio con DRUMS en la ranura 2 y SINTE en la 5 (con huecos), sonidos y mezcla cambiados.
fn sample() -> (StudioShared, Arrangement) {
    let s = shared();
    s.slot(t(2)).set_kind(Some(TrackKind::Drums));
    s.slot(t(5)).set_kind(Some(TrackKind::Sinte));
    s.slot(t(5)).synth.set(ParamId::Cutoff, 432.0).unwrap();
    let drums = &s.slot(t(2)).drums;
    drums.params.set(DrumParamId::Seq, 1.0).unwrap();
    drums.params.set(DrumParamId::KickTune, 51.0).unwrap();
    drums.bank.set_step(
        PatternIndex::new(0).unwrap(),
        Track::Snare,
        StepIndex::new(4).unwrap(),
        Step::Accent,
    );
    s.params.set(StudioParamId::TEMPO, 93.5).unwrap();
    s.params.set(StudioParamId::METRONOME, 1.0).unwrap();
    s.params.set(StudioParamId::volume(t(5)), 0.5).unwrap();
    s.params.set(StudioParamId::pan(t(5)), -0.25).unwrap();
    s.params.set(StudioParamId::solo(t(2)), 1.0).unwrap();
    let mut a = Arrangement::new();
    a.add(Clip::new(t(2), 0, TICKS_PER_BAR, vec![note(0, 36), note(960, 38)]).unwrap())
        .unwrap();
    let points = [
        sinte_core::studio::AutoPoint {
            tick: 0,
            value: 300.0,
        },
        sinte_core::studio::AutoPoint {
            tick: 1_920,
            value: 4_000.5,
        },
    ];
    a.write_automation(t(5), AutoTarget::Synth(ParamId::Cutoff), &points)
        .unwrap();
    a.write_automation(t(2), AutoTarget::Pan, &points[..1])
        .unwrap();
    a.add(Clip::new(t(5), TICKS_PER_BAR, 2 * TICKS_PER_BAR, vec![note(10, 40)]).unwrap())
        .unwrap();
    (s, a)
}

#[test]
fn capture_compacts_tracks_and_renumbers_clips() {
    let (s, a) = sample();
    let p = Project::capture("Demo", &s, &a);
    assert_eq!(p.tracks.len(), 2);
    assert_eq!(p.tracks[0].sound.kind(), TrackKind::Drums);
    assert!(p.tracks[0].solo);
    assert!((p.tracks[1].volume - 0.5).abs() < 1e-6);
    let tracks: Vec<usize> = p
        .arrangement
        .clips()
        .iter()
        .map(|c| c.track().get())
        .collect();
    assert_eq!(tracks, vec![0, 1]);
    assert!(matches!(p.tracks[0].sound, Sound::Drums { seq: true, .. }));
}

#[test]
fn json_round_trip_is_exact() {
    let (s, a) = sample();
    let p = Project::capture("Demo", &s, &a);
    let text = p.to_json();
    assert!(text.contains("\"format\": \"sinte-studio-project\""));
    let back = Project::from_json(&text).unwrap();
    assert_eq!(back, p);
}

#[test]
fn apply_restores_the_studio() {
    let (s, a) = sample();
    let p = Project::capture("Demo", &s, &a);
    let target = shared();
    target.slot(t(7)).set_kind(Some(TrackKind::Sinte));
    target.params.set(StudioParamId::volume(t(7)), 0.1).unwrap();
    let arrangement = p.apply(&target);
    assert_eq!(arrangement, p.arrangement);
    let kinds: Vec<_> = target.tracks().collect();
    assert_eq!(
        kinds,
        vec![(t(0), TrackKind::Drums), (t(1), TrackKind::Sinte)]
    );
    assert!((target.params.get(StudioParamId::volume(t(7))) - 1.0).abs() < 1e-6);
    assert!((target.params.get(StudioParamId::TEMPO) - 93.5).abs() < 1e-6);
    assert!((target.slot(t(1)).synth.get(ParamId::Cutoff) - 432.0).abs() < 1e-3);
    assert!(target.slot(t(0)).drums.params.get(DrumParamId::Seq) >= 0.5);
    // Capturar de nuevo da el mismo proyecto.
    assert_eq!(Project::capture("Demo", &target, &arrangement), p);
}

fn with(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "{from}");
    text.replacen(from, to, 1)
}

#[test]
fn invalid_projects_are_rejected() {
    let (s, a) = sample();
    let good = Project::capture("Demo", &s, &a).to_json();
    assert_eq!(Project::from_json("{"), Err(ProjectError::Json(1, 1)));
    assert_eq!(
        Project::from_json(&with(&good, "sinte-studio-project", "sinte-preset")),
        Err(ProjectError::WrongFormat)
    );
    // Las claves salen ordenadas: la última `version` es la del proyecto (la de los sonidos va antes).
    let (head, tail) = good.rsplit_once("\"version\": 1").unwrap();
    assert_eq!(
        Project::from_json(&format!("{head}\"version\": 9{tail}")),
        Err(ProjectError::UnsupportedVersion(9))
    );
    let cases = [
        ("\"kind\": \"drums\"", "\"kind\": \"tuba\""),
        ("\"track\": 1", "\"track\": 5"),
        ("\"length\": 7680", "\"length\": 100"),
        ("\"tempo\": 93.5", "\"tempo\": \"rápido\""),
        ("\"mute\": false", "\"mute\": 3"),
        ("101", "0"),
        ("101", "128"),
        (
            "\"format\": \"sinte-drums-kit\"",
            "\"format\": \"sinte-preset\"",
        ),
    ];
    for (from, to) in cases {
        let result = Project::from_json(&with(&good, from, to));
        assert!(result.is_err(), "{from} → {to}");
    }
    let huge = " ".repeat(usize::try_from(MAX_PROJECT_BYTES).unwrap() + 1);
    assert_eq!(Project::from_json(&huge), Err(ProjectError::TooLarge));
}

#[test]
fn automation_survives_the_round_trip_and_is_validated() {
    let (s, a) = sample();
    let p = Project::capture("Demo", &s, &a);
    assert_eq!(p.arrangement.lanes().len(), 2);
    let text = p.to_json();
    assert!(text.contains("\"sinte:cutoff\""));
    assert_eq!(Project::from_json(&text).unwrap(), p);
    let wrong_kind = with(&text, "\"sinte:cutoff\"", "\"drums:kick_tune\"");
    assert!(
        Project::from_json(&wrong_kind).is_err(),
        "parámetro de otro tipo de pista"
    );
    let old = Project::empty("Vieja")
        .to_json()
        .replace("\"automation\": [],", "");
    assert!(
        Project::from_json(&old).is_ok(),
        "proyectos sin automatización"
    );
}

#[test]
fn out_of_range_mix_is_clamped() {
    let mut p = Project::empty("x");
    p.tracks.push(TrackState::new(TrackKind::Sinte));
    let text = with(&p.to_json(), "\"volume\": 1", "\"volume\": 9");
    let text = with(&text, "\"tempo\": 120", "\"tempo\": 1000");
    let back = Project::from_json(&text).unwrap();
    assert!((back.tracks[0].volume - 2.0).abs() < 1e-6);
    assert!((back.tempo - 300.0).abs() < 1e-6);
}

#[test]
fn too_many_tracks_is_rejected() {
    let mut p = Project::empty("x");
    for _ in 0..8 {
        p.tracks.push(TrackState::new(TrackKind::Drums));
    }
    let text = p.to_json();
    assert!(Project::from_json(&text).is_ok());
    let nine = with(
        &text,
        "\"tracks\": [",
        &format!(
            "\"tracks\": [{},",
            track_to_json(&TrackState::new(TrackKind::Sinte))
        ),
    );
    assert!(matches!(
        Project::from_json(&nine),
        Err(ProjectError::Invalid(_))
    ));
}

// --- Pistas SAMPLER (spec 014, T063) ---

#[test]
fn a_sampler_track_round_trips_with_its_preset_and_sample_path() {
    let s = shared();
    s.slot(t(1)).set_kind(Some(TrackKind::Sampler));
    let params = &s.slot(t(1)).sampler.params;
    params
        .set(sinte_core::sampler::SamplerParamId::Mode, 1.0)
        .unwrap();
    params
        .set(sinte_core::sampler::SamplerParamId::Cutoff, 900.0)
        .unwrap();
    let path = std::env::temp_dir().join("voz.wav");
    let sample = SampleRef::Path(path.to_str().unwrap().to_owned());
    let mut a = Arrangement::new();
    a.add(Clip::new(t(1), 0, TICKS_PER_BAR, vec![note(0, 60)]).unwrap())
        .unwrap();
    let p = Project::capture_with("Voces", &s, &a, |track| {
        if track == t(1) {
            sample.clone()
        } else {
            SampleRef::None
        }
    });
    let text = p.to_json();
    assert!(text.contains("\"kind\": \"sampler\""), "{text}");
    assert!(text.contains("sinte-sampler-preset") && text.contains("voz.wav"));
    let back = Project::from_json(&text).unwrap();
    assert_eq!(back, p);
    let refs: Vec<_> = back.sample_refs().collect();
    assert_eq!(refs, vec![(t(0), &sample)]);
    // Aplicar deja el tipo y los parámetros en la ranura.
    let target = shared();
    back.apply(&target);
    assert_eq!(target.slot(t(0)).kind(), Some(TrackKind::Sampler));
    let cutoff = target
        .slot(t(0))
        .sampler
        .params
        .get(sinte_core::sampler::SamplerParamId::Cutoff);
    assert!((cutoff - 900.0).abs() < 1e-3);
}

#[test]
fn projects_without_sampler_tracks_do_not_mention_it() {
    let (s, a) = sample();
    let p = Project::capture("Demo", &s, &a);
    let text = p.to_json();
    assert!(!text.contains("sampler"), "{text}");
    assert_eq!(p.sample_refs().count(), 0);
    assert_eq!(Project::from_json(&text).unwrap(), p);
}

#[test]
fn an_invalid_sampler_sound_rejects_the_project() {
    let text = r#"{"format":"sinte-studio-project","version":1,"name":"X","tempo":120,
        "metronome":false,"master_volume":0.8,"clips":[],"automation":[],
        "tracks":[{"kind":"sampler","volume":1,"pan":0,"mute":false,"solo":false,
        "sound":{"format":"sinte-sampler-preset","version":1,"params":{},"sample":{"path":"rel.wav"}}}]}"#;
    assert!(matches!(
        Project::from_json(text),
        Err(ProjectError::Sound(1, PresetError::InvalidSample(_)))
    ));
}
