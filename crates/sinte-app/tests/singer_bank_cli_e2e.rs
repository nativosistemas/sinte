//! End-to-end de `sinte-voz` con bancos de voz (spec 023, contracts/cli.md). Usa el banco
//! sintético: ningún banco de terceros entra en los tests.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use assert_cmd::Command;
use predicates::str::contains;
use sinte_preset::singer::bank::write_synthetic_bank;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn voz() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sinte-voz"));
    cmd.env_remove("RUST_LOG");
    cmd.env(
        "SINTE_PRESET_DIR",
        std::env::temp_dir().join("sinte-voz-bank-e2e-empty"),
    );
    cmd.args(["--log-level", "warn"]);
    cmd
}

fn bank(dir: &TempDir) -> PathBuf {
    let path = dir.path().join("banco");
    write_synthetic_bank(&path).unwrap();
    path
}

fn score(dir: &TempDir, extra: &str) -> PathBuf {
    let path = dir.path().join("partitura.json");
    let version = if extra.is_empty() { 1 } else { 2 };
    let json = format!(
        r#"{{"format":"sinte-voz-score","version":{version},"name":"Prueba","tempo":120,
        "sound":{{"preset":"Init"}},"lyric":"ca sa ma"{extra},
        "notes":[{{"note":57,"start":0,"length":1}},{{"note":60,"start":1,"length":1}},
                 {{"note":64,"start":2,"length":1}}]}}"#
    );
    std::fs::write(&path, json).unwrap();
    path
}

fn samples(path: &Path) -> Vec<f32> {
    let mut reader = hound::WavReader::open(path).unwrap();
    reader.samples::<f32>().map(Result::unwrap).collect()
}

fn render(input: &Path, out: &Path, extra: &[&str]) {
    voz()
        .arg("render")
        .arg(input)
        .arg(out)
        .args(["--tail", "0.5"])
        .args(extra)
        .assert()
        .success();
}

#[test]
fn info_reports_the_synthetic_bank() {
    let dir = TempDir::new().unwrap();
    let folder = bank(&dir);
    voz()
        .args(["banco", "info"])
        .arg(&folder)
        .assert()
        .success()
        .stdout(contains("banco: Sinte Sintética"))
        .stdout(contains("esquema: es-vccv"))
        .stdout(contains("atribución:"));
    voz()
        .args(["banco", "info", "--scheme", "cv"])
        .arg(&folder)
        .assert()
        .success()
        .stdout(contains("esquema: cv"));
}

#[test]
fn info_exit_codes() {
    let dir = TempDir::new().unwrap();
    voz()
        .args(["banco", "info"])
        .arg(dir.path().join("no-existe"))
        .assert()
        .code(2)
        .stderr(contains("banco de voz"));
    // Carpeta sin oto.ini: banco rechazado (error de ejecución).
    voz()
        .args(["banco", "info"])
        .arg(dir.path())
        .assert()
        .code(1)
        .stderr(contains("oto.ini"));
}

#[test]
fn renders_with_a_bank() {
    let dir = TempDir::new().unwrap();
    let folder = bank(&dir);
    let input = score(&dir, "");
    let (formant, a, b, forced) = (
        dir.path().join("f.wav"),
        dir.path().join("a.wav"),
        dir.path().join("b.wav"),
        dir.path().join("forced.wav"),
    );
    let folder_arg = folder.to_str().unwrap();
    render(&input, &formant, &[]);
    render(&input, &a, &["--bank", folder_arg]);
    render(&input, &b, &["--bank", folder_arg, "--scheme", "es-vccv"]);
    render(
        &input,
        &forced,
        &["--bank", folder_arg, "--engine", "formantes"],
    );
    let (sf, sa) = (samples(&formant), samples(&a));
    assert_eq!(sa, samples(&b), "el render con banco es determinista");
    assert_ne!(sa, sf, "con banco suena distinto que con formantes");
    assert_eq!(samples(&forced), sf, "--engine formantes ignora el banco");
    assert!(sa.iter().all(|s| s.is_finite()));
    assert!(sa.iter().fold(0.0_f32, |m, s| m.max(s.abs())) > 0.01);
}

#[test]
fn a_v2_score_names_its_bank_relative_to_itself() {
    let dir = TempDir::new().unwrap();
    let folder = bank(&dir);
    let input = score(&dir, r#","engine":"banco","bank":{"path":"banco"}"#);
    let (by_score, by_flag) = (dir.path().join("s.wav"), dir.path().join("c.wav"));
    render(&input, &by_score, &[]);
    let plain = score(&dir, "");
    render(&plain, &by_flag, &["--bank", folder.to_str().unwrap()]);
    assert_eq!(samples(&by_score), samples(&by_flag));
}

#[test]
fn a_missing_bank_is_a_usage_error() {
    let dir = TempDir::new().unwrap();
    let input = score(&dir, "");
    voz()
        .arg("render")
        .arg(&input)
        .arg(dir.path().join("x.wav"))
        .args(["--bank"])
        .arg(dir.path().join("no-existe"))
        .assert()
        .code(2);
    assert!(!dir.path().join("x.wav").exists());
}
