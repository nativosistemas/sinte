//! End-to-end del binario `sinte-studio` (Historia 7, `specs/010-sinte-studio/contracts/cli.md`).
//! Sin dispositivo de audio ni pantalla.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use assert_cmd::Command;
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;
use sinte_core::Note;
use sinte_core::constants::TICKS_PER_BAR;
use sinte_core::studio::{Clip, ClipNote, TrackIndex, TrackKind};
use sinte_preset::studio::{Project, TrackState};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn studio() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sinte-studio"));
    cmd.env_remove("RUST_LOG");
    cmd
}

/// Proyecto de 2 compases a 120 BPM: batería en el 1, bajo en el 2.
fn project(dir: &TempDir) -> PathBuf {
    let mut p = Project::empty("Demo");
    p.tracks.push(TrackState::new(TrackKind::Drums));
    p.tracks.push(TrackState::new(TrackKind::Sinte));
    let note = |offset, value| ClipNote {
        offset,
        length: 480,
        note: Note::new(value).unwrap(),
        velocity: 100,
    };
    let (drums, bass) = (TrackIndex::new(0).unwrap(), TrackIndex::new(1).unwrap());
    p.arrangement
        .add(Clip::new(drums, 0, TICKS_PER_BAR, vec![note(0, 36), note(1_920, 38)]).unwrap())
        .unwrap();
    p.arrangement
        .add(Clip::new(bass, TICKS_PER_BAR, TICKS_PER_BAR, vec![note(0, 36)]).unwrap())
        .unwrap();
    let path = dir.path().join("demo.json");
    std::fs::write(&path, p.to_json()).unwrap();
    path
}

fn frames(path: &Path) -> u32 {
    let reader = hound::WavReader::open(path).unwrap();
    let spec = reader.spec();
    assert_eq!((spec.channels, spec.bits_per_sample), (2, 32));
    reader.duration()
}

#[test]
fn exports_song_plus_tail_deterministically() {
    let dir = TempDir::new().unwrap();
    let song = project(&dir);
    let (a, b) = (dir.path().join("a.wav"), dir.path().join("b.wav"));
    for out in [&a, &b] {
        studio()
            .arg("render")
            .arg(&song)
            .arg(out)
            .args(["--tail", "1"])
            .assert()
            .success()
            .stdout(contains("frames, 48000 Hz"));
    }
    assert_eq!(frames(&a), 8 * 24_000 + 48_000);
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
}

#[test]
fn usage_errors_exit_with_code_2() {
    let dir = TempDir::new().unwrap();
    let song = project(&dir);
    let out = dir.path().join("x.wav");
    studio()
        .arg("render")
        .arg(&song)
        .arg(&out)
        .assert()
        .success();
    studio()
        .arg("render")
        .arg(&song)
        .arg(&out)
        .assert()
        .code(2)
        .stderr(contains("--force"));
    let bad = dir.path().join("bad.json");
    std::fs::write(&bad, "{\"format\": \"otra-cosa\"}").unwrap();
    studio()
        .arg("render")
        .arg(&bad)
        .arg(dir.path().join("y.wav"))
        .assert()
        .code(2)
        .stderr(contains("no es un proyecto"));
    let empty = dir.path().join("empty.json");
    std::fs::write(&empty, Project::empty("Vacío").to_json()).unwrap();
    studio()
        .arg("render")
        .arg(&empty)
        .arg(dir.path().join("z.wav"))
        .assert()
        .code(2)
        .stderr(contains("no tiene clips"));
    studio()
        .arg("render")
        .arg(&song)
        .arg(dir.path().join("w.wav"))
        .args(["--sample-rate", "12345"])
        .assert()
        .code(2);
}

#[test]
fn help_lists_the_commands() {
    studio()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("render"))
        .stdout(contains("play"))
        .stdout(contains("devices"));
}

/// Proyecto de 1 compás con una pista SAMPLER que toca `sample` (spec 014, T065).
fn sampler_project(dir: &TempDir, sample: &Path) -> PathBuf {
    let mut p = Project::empty("Voces");
    let mut track = TrackState::new(TrackKind::Sampler);
    if let sinte_preset::studio::Sound::Sampler(preset) = &mut track.sound {
        preset.sample =
            sinte_preset::sampler::loader::SampleRef::Path(sample.to_str().unwrap().to_owned());
    }
    p.tracks.push(track);
    let note = ClipNote {
        offset: 0,
        length: 1_920,
        note: Note::new(60).unwrap(),
        velocity: 100,
    };
    p.arrangement
        .add(Clip::new(TrackIndex::new(0).unwrap(), 0, TICKS_PER_BAR, vec![note]).unwrap())
        .unwrap();
    let path = dir.path().join("voces.json");
    std::fs::write(&path, p.to_json()).unwrap();
    path
}

/// WAV mono de 16 bits: 0,5 s de seno a 330 Hz.
fn sample_wav(dir: &TempDir) -> PathBuf {
    let path = dir.path().join("voz.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&path, spec).unwrap();
    for i in 0..24_000_u32 {
        let v = (std::f64::consts::TAU * 330.0 * f64::from(i) / 48_000.0).sin() * 16_000.0;
        #[allow(clippy::cast_possible_truncation)]
        w.write_sample(v as i16).unwrap();
    }
    w.finalize().unwrap();
    path
}

fn peak(path: &Path) -> f32 {
    hound::WavReader::open(path)
        .unwrap()
        .samples::<f32>()
        .map(|s| s.unwrap().abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_sampler_track_renders_its_sample_deterministically() {
    let dir = TempDir::new().unwrap();
    let sample = sample_wav(&dir);
    let song = sampler_project(&dir, &sample);
    let (a, b) = (dir.path().join("a.wav"), dir.path().join("b.wav"));
    for out in [&a, &b] {
        studio()
            .arg("render")
            .arg(&song)
            .arg(out)
            .args(["--tail", "0.5"])
            .assert()
            .success();
    }
    assert_eq!(frames(&a), 4 * 24_000 + 24_000);
    assert!(peak(&a) > 0.05, "la pista SAMPLER suena");
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
}

#[test]
fn a_missing_sample_warns_and_leaves_the_track_silent() {
    let dir = TempDir::new().unwrap();
    let sample = sample_wav(&dir);
    let song = sampler_project(&dir, &sample);
    std::fs::remove_file(&sample).unwrap();
    let out = dir.path().join("a.wav");
    studio()
        .arg("render")
        .arg(&song)
        .arg(&out)
        .args(["--tail", "0.5"])
        .assert()
        .success()
        .stderr(contains("sample_missing").and(contains("voz.wav")));
    assert!(peak(&out) < 1e-6, "silencio");
}
