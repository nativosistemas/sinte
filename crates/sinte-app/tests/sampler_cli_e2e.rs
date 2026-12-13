//! End-to-end del binario `sinte-sampler` (Historias 6 y 8, `specs/014-sinte-sampler/contracts/cli.md`).
//! Sin dispositivo de audio ni pantalla.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use assert_cmd::Command;
use predicates::str::contains;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn sampler() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sinte-sampler"));
    cmd.env_remove("RUST_LOG");
    cmd.env(
        "SINTE_PRESET_DIR",
        std::env::temp_dir().join("sinte-sampler-e2e-empty"),
    );
    cmd
}

/// WAV mono de 16 bits con un seno de 0,5 s a 44,1 kHz.
fn source(dir: &TempDir) -> PathBuf {
    let path = dir.path().join("seno.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&path, spec).unwrap();
    for i in 0..22_050_u32 {
        let t = f64::from(i) / 44_100.0;
        let v = (std::f64::consts::TAU * 220.0 * t).sin() * 16_000.0;
        #[allow(clippy::cast_possible_truncation)]
        w.write_sample(v as i16).unwrap();
    }
    w.finalize().unwrap();
    path
}

fn frames(path: &Path) -> (u32, u32) {
    let reader = hound::WavReader::open(path).unwrap();
    let spec = reader.spec();
    assert_eq!((spec.channels, spec.bits_per_sample), (2, 32));
    assert_eq!(spec.sample_format, hound::SampleFormat::Float);
    (reader.duration(), spec.sample_rate)
}

#[test]
fn renders_duration_plus_tail_at_the_requested_rate() {
    let dir = TempDir::new().unwrap();
    let out = dir.path().join("a.wav");
    sampler()
        .args(["render", "--duration", "0.5", "--tail", "0.25"])
        .args(["--sample-rate", "96000", "--note", "72", "--velocity", "90"])
        .arg("--sample")
        .arg(source(&dir))
        .arg(&out)
        .assert()
        .success();
    assert_eq!(frames(&out), (72_000, 96_000));
    let peak = hound::WavReader::open(&out)
        .unwrap()
        .samples::<f32>()
        .map(|s| s.unwrap().abs())
        .fold(0.0, f32::max);
    assert!(peak > 0.05 && peak <= 1.0, "{peak}");
}

#[test]
fn same_command_same_bytes() {
    let dir = TempDir::new().unwrap();
    let sample = source(&dir);
    let (a, b) = (dir.path().join("a.wav"), dir.path().join("b.wav"));
    for out in [&a, &b] {
        sampler()
            .args(["render", "--note", "55", "--sample"])
            .arg(&sample)
            .arg(out)
            .assert()
            .success();
    }
    assert_eq!(
        frames(&a),
        (3 * 48_000, 48_000),
        "1 s + 2 s de cola por defecto"
    );
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
}

#[test]
fn an_invalid_sample_exits_1_without_writing() {
    let dir = TempDir::new().unwrap();
    let bad = dir.path().join("roto.wav");
    std::fs::write(&bad, b"no soy un wav").unwrap();
    let out = dir.path().join("a.wav");
    sampler()
        .args(["render", "--sample"])
        .arg(&bad)
        .arg(&out)
        .assert()
        .code(1)
        .stderr(contains("error: roto.wav no es un archivo WAV válido.\n"));
    assert!(!out.exists());
    sampler()
        .args(["render", "--sample"])
        .arg(dir.path().join("nada.wav"))
        .arg(&out)
        .assert()
        .code(1)
        .stderr(contains("nada.wav"));
    assert!(!out.exists());
}

#[test]
fn usage_errors_exit_2_without_writing() {
    let dir = TempDir::new().unwrap();
    let sample = source(&dir);
    let out = dir.path().join("a.wav");
    for bad in [
        ["--note", "128"],
        ["--velocity", "0"],
        ["--duration", "61"],
        ["--duration", "0"],
        ["--tail", "31"],
        ["--sample-rate", "22050"],
    ] {
        sampler()
            .arg("render")
            .args(bad)
            .arg("--sample")
            .arg(&sample)
            .arg(&out)
            .assert()
            .code(2);
        assert!(!out.exists(), "{bad:?}");
    }
    // Un preset de otro instrumento o que no existe.
    let sinte = dir.path().join("bajo.json");
    std::fs::write(
        &sinte,
        r#"{"format":"sinte-preset","version":1,"params":{}}"#,
    )
    .unwrap();
    for preset in [sinte.to_str().unwrap(), "No existe"] {
        sampler()
            .args(["render", "--preset", preset])
            .arg(&out)
            .assert()
            .code(2);
        assert!(!out.exists(), "{preset}");
    }
    // Salida existente sin --force.
    std::fs::write(&out, b"previo").unwrap();
    sampler()
        .args(["render", "--sample"])
        .arg(&sample)
        .arg(&out)
        .assert()
        .code(2)
        .stderr(contains("--force"));
    assert_eq!(std::fs::read(&out).unwrap(), b"previo");
    sampler()
        .args(["render", "--force", "--sample"])
        .arg(&sample)
        .arg(&out)
        .assert()
        .success();
    assert_eq!(frames(&out).0, 3 * 48_000);
}

#[test]
fn presets_lists_factory_then_user() {
    let dir = TempDir::new().unwrap();
    let user = dir.path().join("sampler");
    std::fs::create_dir_all(&user).unwrap();
    std::fs::write(
        user.join("Voz.json"),
        r#"{"format":"sinte-sampler-preset","version":1,"name":"Voz","params":{}}"#,
    )
    .unwrap();
    let output = sampler()
        .env("SINTE_PRESET_DIR", dir.path())
        .arg("presets")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines,
        [
            "fábrica  Init",
            "fábrica  Pluck",
            "fábrica  Warm Pad",
            "fábrica  Sub Bass",
            "usuario  Voz",
        ]
    );
}

#[test]
fn factory_presets_render_with_their_embedded_sample_and_same_bytes() {
    let dir = TempDir::new().unwrap();
    let (a, b) = (dir.path().join("a.wav"), dir.path().join("b.wav"));
    for out in [&a, &b] {
        sampler()
            .args([
                "render",
                "--preset",
                "Warm Pad",
                "--duration",
                "0.5",
                "--tail",
                "0.5",
            ])
            .arg(out)
            .assert()
            .success();
    }
    assert_eq!(frames(&a), (48_000, 48_000));
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
    // Sin --preset ni --sample suena «Init» (seno de fábrica).
    let init = dir.path().join("init.wav");
    sampler().args(["render"]).arg(&init).assert().success();
    assert_eq!(frames(&init).0, 3 * 48_000);
}

#[test]
fn a_user_preset_without_sample_needs_sample() {
    let dir = TempDir::new().unwrap();
    let user = dir.path().join("sampler");
    std::fs::create_dir_all(&user).unwrap();
    std::fs::write(
        user.join("Vacio.json"),
        r#"{"format":"sinte-sampler-preset","version":1,"name":"Vacio","params":{"mode":"loop"}}"#,
    )
    .unwrap();
    let out = dir.path().join("a.wav");
    sampler()
        .env("SINTE_PRESET_DIR", dir.path())
        .args(["render", "--preset", "Vacio"])
        .arg(&out)
        .assert()
        .code(2)
        .stderr(contains("el preset «Vacio» no tiene sample; usa --sample"));
    assert!(!out.exists());
    sampler()
        .env("SINTE_PRESET_DIR", dir.path())
        .args(["render", "--preset", "Vacio", "--sample"])
        .arg(source(&dir))
        .arg(&out)
        .assert()
        .success();
}
