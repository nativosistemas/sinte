//! End-to-end del binario `sinte-voz` (spec 022, `specs/022-sinte-voz/contracts/cli.md`).
//! Sin dispositivo de audio ni pantalla.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use assert_cmd::Command;
use predicates::prelude::PredicateBooleanExt as _;
use predicates::str::contains;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn voz() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sinte-voz"));
    cmd.env_remove("RUST_LOG");
    cmd.env(
        "SINTE_PRESET_DIR",
        std::env::temp_dir().join("sinte-voz-e2e-empty"),
    );
    cmd
}

fn score(dir: &TempDir, lyric: &str, sound: &str) -> PathBuf {
    let path = dir.path().join("partitura.json");
    let json = format!(
        r#"{{"format":"sinte-voz-score","version":1,"name":"Prueba","tempo":120,
        "sound":{sound},"lyric":"{lyric}",
        "notes":[{{"note":60,"start":0,"length":1}},{{"note":64,"start":1,"length":1}},
                 {{"note":67,"start":2,"length":2}}]}}"#
    );
    std::fs::write(&path, json).unwrap();
    path
}

fn samples(path: &Path) -> (Vec<f32>, u32) {
    let mut reader = hound::WavReader::open(path).unwrap();
    let spec = reader.spec();
    assert_eq!((spec.channels, spec.bits_per_sample), (2, 32));
    let data = reader.samples::<f32>().map(Result::unwrap).collect();
    (data, spec.sample_rate)
}

#[test]
fn renders_a_score_deterministically() {
    let dir = TempDir::new().unwrap();
    let input = score(&dir, "la lu na", r#"{"preset":"Tenor"}"#);
    let a = dir.path().join("a.wav");
    let b = dir.path().join("b.wav");
    for out in [&a, &b] {
        voz()
            .args(["--log-level", "warn", "render"])
            .arg(&input)
            .arg(out)
            .args(["--sample-rate", "44100"])
            .assert()
            .success()
            .stdout(contains("44100 Hz"));
    }
    let (sa, rate) = samples(&a);
    assert_eq!(rate, 44_100);
    assert_eq!(sa, samples(&b).0);
    assert!(sa.iter().all(|s| s.is_finite()));
    let peak = sa.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!(peak > 0.01, "el render está en silencio ({peak})");
}

#[test]
fn refuses_to_overwrite_without_force() {
    let dir = TempDir::new().unwrap();
    let input = score(&dir, "sol", r#"{"preset":"Init"}"#);
    let out = dir.path().join("a.wav");
    std::fs::write(&out, b"x").unwrap();
    voz()
        .arg("render")
        .arg(&input)
        .arg(&out)
        .assert()
        .code(2)
        .stderr(contains("--force"));
    voz()
        .arg("render")
        .arg(&input)
        .arg(&out)
        .arg("--force")
        .assert()
        .success();
}

#[test]
fn invalid_lyric_is_a_runtime_error_with_its_position() {
    let dir = TempDir::new().unwrap();
    let input = score(&dir, "sol_es", r#"{"preset":"Init"}"#);
    voz()
        .arg("render")
        .arg(&input)
        .arg(dir.path().join("a.wav"))
        .assert()
        .code(1)
        .stderr(contains("posición 4"));
}

#[test]
fn unknown_preset_is_a_usage_error() {
    let dir = TempDir::new().unwrap();
    let input = score(&dir, "sol", r#"{"preset":"Init"}"#);
    voz()
        .arg("render")
        .arg(&input)
        .arg(dir.path().join("a.wav"))
        .args(["--preset", "NoExiste"])
        .assert()
        .code(2);
}

#[test]
fn extra_syllables_are_reported() {
    let dir = TempDir::new().unwrap();
    let input = score(&dir, "ma ri po sa", r#"{"preset":"Init"}"#);
    voz()
        .args(["--log-level", "warn", "render"])
        .arg(&input)
        .arg(dir.path().join("a.wav"))
        .assert()
        .success()
        .stdout(contains("aviso:"));
}

#[test]
fn phonemes_follow_the_dialect() {
    voz()
        .args(["--log-level", "warn", "phonemes", "llamo"])
        .assert()
        .success()
        .stdout(contains("lla·mo").and(contains("ʒ a")));
    voz()
        .args([
            "--log-level",
            "warn",
            "phonemes",
            "llamo",
            "--dialect",
            "neutro",
        ])
        .assert()
        .success()
        .stdout(contains("ʝ a"));
}

#[test]
fn phonemes_by_note_from_a_score() {
    let dir = TempDir::new().unwrap();
    let input = score(&dir, "can ción", r#"{"preset":"Init"}"#);
    voz()
        .args(["--log-level", "warn", "phonemes", "--score"])
        .arg(&input)
        .assert()
        .success()
        .stdout(contains("C4").and(contains("can")).and(contains("—")));
}

#[test]
fn lists_factory_presets() {
    voz()
        .args(["--log-level", "warn", "presets"])
        .assert()
        .success()
        .stdout(contains("Tenor").and(contains("Susurro")));
}
