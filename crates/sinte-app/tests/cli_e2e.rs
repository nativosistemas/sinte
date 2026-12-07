//! End-to-end del binario `sinte` (US3, US4). Sin dispositivo de audio ni pantalla.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]

use assert_cmd::Command;
use predicates::str::contains;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn sinte() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sinte-osc"));
    cmd.env_remove("RUST_LOG");
    cmd
}

fn wav_in(dir: &TempDir, name: &str) -> PathBuf {
    dir.path().join(name)
}

fn read_left(path: &Path) -> (hound::WavSpec, Vec<f32>) {
    let mut reader = hound::WavReader::open(path).unwrap();
    let spec = reader.spec();
    let samples: Vec<f32> = reader.samples::<f32>().map(Result::unwrap).collect();
    (
        spec,
        samples.as_chunks::<2>().0.iter().map(|f| f[0]).collect(),
    )
}

fn measure_hz(samples: &[f32], rate: u32) -> f64 {
    let crossings: Vec<f64> = samples
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
        .map(|(i, w)| i as f64 + f64::from(-w[0] / (w[1] - w[0])))
        .collect();
    let span = crossings.last().unwrap() - crossings.first().unwrap();
    (crossings.len() - 1) as f64 * f64::from(rate) / span
}

#[test]
fn render_saw_a4_produces_valid_wav() {
    let dir = TempDir::new().unwrap();
    let out = wav_in(&dir, "a4.wav");
    sinte()
        .args(["render", "--note", "69", "--waveform", "saw"])
        .arg(&out)
        .assert()
        .success();
    let (spec, left) = read_left(&out);
    assert_eq!(spec.channels, 2);
    assert_eq!(spec.sample_rate, 48_000);
    assert_eq!(spec.sample_format, hound::SampleFormat::Float);
    assert_eq!(left.len(), 48_000);
    let hz = measure_hz(&left[480..40_000], 48_000);
    assert!((hz - 440.0).abs() / 440.0 < 0.005, "{hz}");
    assert_eq!(*left.last().unwrap(), 0.0, "termina en silencio");
}

#[test]
fn negative_coarse_is_accepted() {
    let dir = TempDir::new().unwrap();
    let out = wav_in(&dir, "low.wav");
    sinte()
        .args(["render", "--coarse", "-12", "--sample-rate", "44100"])
        .arg(&out)
        .assert()
        .success();
    let (spec, left) = read_left(&out);
    assert_eq!(spec.sample_rate, 44_100);
    let hz = measure_hz(&left[441..40_000], 44_100);
    assert!((hz - 220.0).abs() / 220.0 < 0.005, "{hz}");
}

#[test]
fn out_of_range_duration_is_usage_error() {
    let dir = TempDir::new().unwrap();
    sinte()
        .args(["render", "--seconds", "1000"])
        .arg(wav_in(&dir, "x.wav"))
        .assert()
        .code(2)
        .stderr(contains("60"));
}

#[test]
fn invalid_extension_is_usage_error() {
    let dir = TempDir::new().unwrap();
    sinte()
        .arg("render")
        .arg(wav_in(&dir, "x.mp3"))
        .assert()
        .code(2);
}

#[test]
fn does_not_overwrite_without_force() {
    let dir = TempDir::new().unwrap();
    let out = wav_in(&dir, "same.wav");
    sinte()
        .args(["render", "--seconds", "0.1"])
        .arg(&out)
        .assert()
        .success();
    sinte()
        .args(["render", "--seconds", "0.1"])
        .arg(&out)
        .assert()
        .code(2);
    sinte()
        .args(["render", "--seconds", "0.1", "--force"])
        .arg(&out)
        .assert()
        .success();
}

#[test]
fn renders_are_bit_identical_for_same_seed() {
    let dir = TempDir::new().unwrap();
    let render = |name: &str| {
        let out = wav_in(&dir, name);
        sinte()
            .args([
                "render",
                "--waveform",
                "noise",
                "--phase-rand",
                "1",
                "--seed",
                "7",
                "--seconds",
                "0.25",
            ])
            .arg(&out)
            .assert()
            .success();
        std::fs::read(out).unwrap()
    };
    assert_eq!(render("a.wav"), render("b.wav"));
}

#[test]
fn json_logs_contain_render_events() {
    let dir = TempDir::new().unwrap();
    let output = sinte()
        .args(["--log-format", "json", "render", "--seconds", "0.1"])
        .arg(wav_in(&dir, "log.wav"))
        .output()
        .unwrap();
    assert!(output.status.success());
    let events: Vec<String> = String::from_utf8(output.stderr)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("cada línea es JSON"))
        .filter_map(|v| v["fields"]["event"].as_str().map(str::to_owned))
        .collect();
    for expected in [
        "app_started",
        "render_started",
        "render_finished",
        "app_stopped",
    ] {
        assert!(
            events.iter().any(|e| e == expected),
            "falta {expected} en {events:?}"
        );
    }
}

#[test]
fn help_and_version() {
    sinte()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("render"));
    sinte()
        .arg("--version")
        .assert()
        .success()
        .stdout(contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn filter_options_darken_the_render() {
    let dir = TempDir::new().unwrap();
    let brightness = |name: &str, extra: &[&str]| {
        let out = wav_in(&dir, name);
        sinte()
            .args([
                "render",
                "--note",
                "45",
                "--waveform",
                "saw",
                "--seconds",
                "0.5",
            ])
            .args(extra)
            .arg(&out)
            .assert()
            .success();
        let (_, left) = read_left(&out);
        let body = &left[480..20_000];
        let diff: f32 = body.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
        let total: f32 = body.iter().map(|s| s * s).sum();
        diff / total
    };
    let open = brightness("open.wav", &[]);
    let closed = brightness(
        "closed.wav",
        &["--filter", "lp", "--cutoff", "400", "--resonance", "0.3"],
    );
    assert!(closed < open * 0.1, "{closed} vs {open}");
}

#[test]
fn out_of_range_cutoff_is_usage_error() {
    let dir = TempDir::new().unwrap();
    sinte()
        .args(["render", "--cutoff", "5"])
        .arg(wav_in(&dir, "x.wav"))
        .assert()
        .failure()
        .code(2);
}

#[test]
fn vibrato_option_modulates_pitch() {
    let dir = TempDir::new().unwrap();
    let out = wav_in(&dir, "vib.wav");
    sinte()
        .args([
            "render",
            "--note",
            "69",
            "--vibrato",
            "100",
            "--lfo-rate",
            "4",
        ])
        .arg(&out)
        .assert()
        .success();
    let (_, left) = read_left(&out);
    // Ventanas de 25 ms: la frecuencia media de cada una oscila ±100 cents alrededor de 440 Hz.
    let hz: Vec<f64> = left[480..40_000]
        .chunks(1_200)
        .map(|w| measure_hz(w, 48_000))
        .collect();
    let max = hz.iter().copied().fold(0.0, f64::max);
    let min = hz.iter().copied().fold(f64::MAX, f64::min);
    assert!(max > 455.0 && min < 425.0, "{min:.1}..{max:.1}");
}

#[test]
fn out_of_range_lfo_rate_is_usage_error() {
    let dir = TempDir::new().unwrap();
    sinte()
        .args(["render", "--lfo-rate", "50"])
        .arg(wav_in(&dir, "x.wav"))
        .assert()
        .failure()
        .code(2);
}

#[test]
fn presets_command_lists_factory_and_user_presets() {
    let dir = TempDir::new().unwrap();
    let library = sinte_preset::PresetLibrary::new(dir.path());
    library
        .save(&sinte_preset::Preset::defaults("Mi Sonido"))
        .unwrap();
    sinte()
        .env("SINTE_PRESET_DIR", dir.path())
        .arg("presets")
        .assert()
        .success()
        .stdout(contains("Pluck Bass"))
        .stdout(contains("Mi Sonido"));
}

#[test]
fn render_with_factory_and_file_presets() {
    let dir = TempDir::new().unwrap();
    let out = wav_in(&dir, "pluck.wav");
    sinte()
        .env("SINTE_PRESET_DIR", dir.path())
        .args(["render", "--note", "40", "--preset", "Pluck Bass"])
        .arg(&out)
        .assert()
        .success();
    let (_, left) = read_left(&out);
    assert!(left.iter().any(|s| s.abs() > 0.05));

    let mut preset = sinte_preset::Preset::defaults("archivo");
    preset.set(sinte_core::ParamId::Volume, 0.0);
    let json = dir.path().join("mudo.json");
    std::fs::write(&json, sinte_preset::to_json(&preset)).unwrap();
    let silent = wav_in(&dir, "mudo.wav");
    sinte()
        .args(["render", "--preset"])
        .arg(&json)
        .arg(&silent)
        .assert()
        .success();
    let (_, left) = read_left(&silent);
    assert!(
        left.iter().all(|s| s.abs() < 1e-6),
        "el preset fija volumen 0"
    );
}

#[test]
fn bad_presets_are_usage_errors() {
    let dir = TempDir::new().unwrap();
    for args in [
        vec!["render", "--preset", "No Existe"],
        vec!["render", "--preset", "Pluck Bass", "--cutoff", "300"],
    ] {
        sinte()
            .env("SINTE_PRESET_DIR", dir.path())
            .args(&args)
            .arg(wav_in(&dir, "x.wav"))
            .assert()
            .failure()
            .code(2);
    }
}

#[test]
fn delay_and_tail_options_render_echoes_after_the_note() {
    let dir = TempDir::new().unwrap();
    let out = wav_in(&dir, "eco.wav");
    sinte()
        .args([
            "render",
            "--seconds",
            "0.1",
            "--tail",
            "1",
            "--delay-time",
            "300",
            "--delay-feedback",
            "0",
            "--delay-mix",
            "1",
        ])
        .arg(&out)
        .assert()
        .success();
    let (_, left) = read_left(&out);
    assert_eq!(left.len(), 4_800 + 48_000, "nota + cola");
    let peak =
        |range: std::ops::Range<usize>| left[range].iter().map(|s| s.abs()).fold(0.0, f32::max);
    assert!(peak(9_000..14_000) < 1e-4, "silencio tras la nota");
    let dry = peak(500..4_000);
    let echo = peak(14_500..19_000);
    assert!(
        (echo / dry - 1.0).abs() < 0.05,
        "eco 300 ms después: {echo} vs {dry}"
    );
}

#[test]
fn out_of_range_effect_options_are_usage_errors() {
    let dir = TempDir::new().unwrap();
    for args in [
        ["render", "--delay-feedback", "1.5"],
        ["render", "--tail", "31"],
    ] {
        sinte()
            .args(args)
            .arg(wav_in(&dir, "x.wav"))
            .assert()
            .failure()
            .code(2);
    }
}
