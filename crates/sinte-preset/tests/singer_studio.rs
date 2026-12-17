//! Sinte Voz en el Studio (spec 022, Historia 5): proyectos con pistas VOZ y letra por clip, y
//! la exportación con el mismo motor que `sinte-voz render`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use sinte_core::SampleRate;
use sinte_core::StereoFrame;
use sinte_core::singer::Lyric;
use sinte_core::studio::{Arrangement, Clip, ClipNote, TrackIndex, TrackKind};
use sinte_core::{Note, constants::TICKS_PER_BAR};
use sinte_preset::singer::{Score, SingerPreset, singer_factory};
use sinte_preset::studio::{Project, TrackState, render::render_project};

fn note(offset: u64, length: u64, value: u8) -> ClipNote {
    ClipNote {
        offset,
        length,
        note: Note::new(value).unwrap(),
        velocity: 100,
    }
}

fn project_with_voice_and_drums() -> Project {
    let mut p = Project::empty("Prueba");
    p.tracks.push(TrackState::new(TrackKind::Drums));
    p.tracks.push(TrackState::new(TrackKind::Singer));
    let mut a = Arrangement::new();
    let voz = TrackIndex::new(1).unwrap();
    let clip = Clip::new(
        voz,
        0,
        TICKS_PER_BAR,
        vec![note(480, 480, 60), note(960, 960, 62)],
    )
    .unwrap()
    .with_lyric(Some(Lyric::parse("can-ta").unwrap()));
    a.add(clip).unwrap();
    p.arrangement = a;
    p
}

#[test]
fn projects_keep_the_lyric_of_each_clip() {
    let p = project_with_voice_and_drums();
    let text = p.to_json();
    assert!(text.contains("\"kind\": \"voz\""));
    assert!(text.contains("\"lyric\": \"can-ta\""));
    let back = Project::from_json(&text).unwrap();
    assert_eq!(back.arrangement, p.arrangement);
    assert_eq!(back.tracks[1].sound.kind(), TrackKind::Singer);
}

#[test]
fn duplicating_moving_and_undoing_keep_the_lyric() {
    let p = project_with_voice_and_drums();
    let mut a = p.arrangement.clone();
    let copy = a.duplicate(0).unwrap();
    assert_eq!(
        a.get(copy).unwrap().lyric().map(Lyric::as_str),
        Some("can-ta")
    );
    a.move_to(0, 4 * TICKS_PER_BAR).unwrap();
    let moved = a
        .clips()
        .iter()
        .find(|c| c.start() == 4 * TICKS_PER_BAR)
        .unwrap();
    assert_eq!(moved.lyric().map(Lyric::as_str), Some("can-ta"));
    // El historial del Studio guarda copias del arreglo: la letra viaja en ellas.
    let snapshot = a.clone();
    a.set_lyric(0, None).unwrap();
    assert_ne!(a, snapshot);
}

#[test]
fn a_lyric_on_another_kind_of_track_is_an_error() {
    let p = project_with_voice_and_drums();
    let text = p.to_json().replace("\"track\": 1", "\"track\": 0");
    let err = Project::from_json(&text).unwrap_err().to_string();
    assert!(err.contains("no es VOZ"), "{err}");
    let bad = p.to_json().replace("can-ta", "sol_es");
    assert!(Project::from_json(&bad).is_err());
}

fn render(project: &Project, frames: u64) -> Vec<StereoFrame> {
    let mut out = Vec::new();
    let mut block = vec![StereoFrame::SILENCE; 1024];
    let sr = SampleRate::for_render(48_000).unwrap();
    render_project::<()>(project, sr, frames, None, &mut block, |b| {
        out.extend_from_slice(b);
        Ok(())
    })
    .unwrap();
    out
}

const SCORE: &str = r#"{"format":"sinte-voz-score","version":1,"name":"x","tempo":120,
  "lyric":"can-ta y no llo-res",
  "notes":[{"note":64,"start":0.5,"length":0.5},{"note":67,"start":1,"length":0.5},
           {"note":67,"start":1.5,"length":0.5},{"note":65,"start":2,"length":0.5},
           {"note":64,"start":2.5,"length":0.5},{"note":62,"start":3,"length":1}]}"#;

#[test]
fn the_export_with_other_tracks_sings_like_the_score_render() {
    let score = Score::from_json(SCORE).unwrap().score;
    let alone = score.to_project(&singer_factory("Init").unwrap()).unwrap();
    let mut with_drums = alone.clone();
    with_drums
        .tracks
        .insert(0, TrackState::new(TrackKind::Drums));
    with_drums.tracks[0].mute = true;
    with_drums
        .arrangement
        .remap_tracks(|t| TrackIndex::new(t.get() + 1));
    let frames = 48_000 * 3;
    let a = render(&alone, frames);
    let b = render(&with_drums, frames);
    assert!(a.iter().any(|f| f.l.abs() > 0.05), "la voz suena");
    assert_eq!(a, b);
    let again = render(&alone, frames);
    assert_eq!(a, again, "determinista");
}

#[test]
fn every_factory_preset_sings() {
    let score = Score::from_json(SCORE).unwrap().score;
    for name in ["Init", "Tenor", "Soprano", "Susurro"] {
        let preset: SingerPreset = singer_factory(name).unwrap();
        let out = render(&score.to_project(&preset).unwrap(), 48_000 * 2);
        assert!(out.iter().any(|f| f.l.abs() > 0.02), "{name}");
        assert!(out.iter().all(|f| f.l.is_finite() && f.l.abs() <= 1.0));
    }
}
