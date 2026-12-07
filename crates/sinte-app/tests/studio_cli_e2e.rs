//! End-to-end del binario `sinte-studio` (Historia 7, `specs/010-sinte-studio/contracts/cli.md`).
//! Sin dispositivo de audio ni pantalla.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use assert_cmd::Command;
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
