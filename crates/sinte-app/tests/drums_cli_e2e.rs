//! End-to-end del binario `sinte-drums` (Historia 4, `specs/009-sinte-drums/contracts/cli.md`).
//! Sin dispositivo de audio ni pantalla.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use assert_cmd::Command;
use predicates::str::contains;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn drums() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sinte-drums"));
    cmd.env_remove("RUST_LOG");
    // Directorio de presets vacío: los nombres se resuelven solo con los kits de fábrica.
    cmd.env(
        "SINTE_PRESET_DIR",
        std::env::temp_dir().join("sinte-drums-e2e-empty"),
    );
    cmd
}

fn wav(dir: &TempDir, name: &str) -> PathBuf {
    dir.path().join(name)
}

fn frames(path: &Path) -> u32 {
    let reader = hound::WavReader::open(path).unwrap();
    let spec = reader.spec();
    assert_eq!((spec.channels, spec.bits_per_sample), (2, 32));
    reader.duration()
}

#[test]
fn renders_bars_plus_tail() {
    let dir = TempDir::new().unwrap();
    let out = wav(&dir, "a.wav");
    drums()
        .args([
            "render",
            "--preset",
            "808 Basic",
            "--bars",
            "4",
            "--tail",
            "1",
        ])
        .arg(&out)
        .assert()
        .success();
    assert_eq!(frames(&out), 4 * 16 * 6_000 + 48_000, "8 s + 1 s a 120 BPM");
}

#[test]
fn same_command_same_bytes() {
    let dir = TempDir::new().unwrap();
    let (a, b) = (wav(&dir, "a.wav"), wav(&dir, "b.wav"));
    for out in [&a, &b] {
        drums()
            .args([
                "render", "--preset", "Electro", "--bars", "2", "--swing", "66",
            ])
            .arg(out)
            .assert()
            .success();
    }
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
}

#[test]
fn overrides_change_the_length() {
    let dir = TempDir::new().unwrap();
    let out = wav(&dir, "t.wav");
    drums()
        .args([
            "render",
            "--preset",
            "House",
            "--tempo",
            "60",
            "--tail",
            "0",
            "--pattern",
            "2",
        ])
        .arg(&out)
        .assert()
        .success();
    assert_eq!(frames(&out), 16 * 12_000, "un compás a 60 BPM");
}

#[test]
fn usage_errors_exit_2_without_writing() {
    let dir = TempDir::new().unwrap();
    let out = wav(&dir, "x.wav");
    let cases: [&[&str]; 7] = [
        &["--tempo", "39"],
        &["--swing", "80"],
        &["--pattern", "17"],
        &["--sample-rate", "22050"],
        &["--bars", "100", "--tempo", "40"],
        &["--preset", "No existe"],
        &["--tail", "31"],
    ];
    for args in cases {
        drums().arg("render").args(args).arg(&out).assert().code(2);
        assert!(!out.exists(), "{args:?} no debe escribir");
    }
    drums()
        .args(["render", "--bars", "100", "--tempo", "40"])
        .arg(&out)
        .assert()
        .code(2)
        .stderr(contains("el máximo es 60 s"));
}

#[test]
fn existing_file_needs_force() {
    let dir = TempDir::new().unwrap();
    let out = wav(&dir, "e.wav");
    std::fs::write(&out, b"previo").unwrap();
    drums().arg("render").arg(&out).assert().code(2);
    assert_eq!(std::fs::read(&out).unwrap(), b"previo");
    drums()
        .args(["render", "--force"])
        .arg(&out)
        .assert()
        .success();
}

#[test]
fn a_sinte_preset_is_not_a_kit() {
    let dir = TempDir::new().unwrap();
    let preset = dir.path().join("bajo.json");
    std::fs::write(
        &preset,
        r#"{"format":"sinte-preset","version":1,"params":{}}"#,
    )
    .unwrap();
    drums()
        .args(["render", "--preset"])
        .arg(&preset)
        .arg(wav(&dir, "k.wav"))
        .assert()
        .code(2);
}

#[test]
fn presets_lists_the_factory_kits() {
    drums()
        .arg("presets")
        .assert()
        .success()
        .stdout(contains("fábrica  Init"))
        .stdout(contains("fábrica  808 Basic"))
        .stdout(contains("fábrica  Electro"));
}
