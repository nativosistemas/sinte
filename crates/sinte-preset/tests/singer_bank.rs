//! Sinte Voz con un banco de voz (spec 023): lectura del banco sintético, canto con el motor de
//! banco (afinación, determinismo, bloques) y robustez ante bancos rotos.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::print_stdout,
    clippy::float_cmp,
    clippy::format_collect
)]

use proptest::prelude::*;
use sinte_core::singer::{
    AliasScheme, Lyric, Singer, SingerParamId, SingerShared, SungNote, VoiceBank, analyze,
    lyric_link,
};
use sinte_core::{EngineMetrics, Note, ParamSource, SampleRate, StereoFrame};
use sinte_preset::singer::bank::{MemFiles, load_bank, load_from, write_synthetic_bank};
use std::sync::{Arc, OnceLock};

/// El banco sintético, generado una vez por proceso.
fn synthetic() -> Arc<VoiceBank> {
    static BANK: OnceLock<Arc<VoiceBank>> = OnceLock::new();
    Arc::clone(BANK.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        write_synthetic_bank(dir.path()).unwrap();
        load_bank(dir.path(), None, "test").unwrap().bank
    }))
}

/// Canta `text` sobre `notes` (nota MIDI, inicio s, duración s) con el banco; canal izquierdo.
fn sing(
    bank: Option<Arc<VoiceBank>>,
    engine: f32,
    text: &str,
    notes: &[(u8, f64, f64)],
    seconds: f64,
    block: usize,
) -> Vec<f32> {
    let sr = 48_000u32;
    let shared = Arc::new(SingerShared::new(Arc::new(EngineMetrics::new())));
    shared.params.set(SingerParamId::Engine, engine).unwrap();
    shared.params.set(SingerParamId::Vibrato, 0.0).unwrap();
    shared.params.set(SingerParamId::ReverbMix, 0.0).unwrap();
    let (_tx, link) = lyric_link();
    let mut s: Singer = Singer::new(
        SampleRate::for_render(sr).unwrap(),
        Arc::clone(&shared),
        link,
    );
    s.set_params_immediate(&shared.snapshot());
    s.set_bank_immediate(bank);
    let sylls = analyze(&Lyric::parse(text).unwrap()).unwrap().syllables;
    let f = |t: f64| (t * f64::from(sr)).round() as u64;
    let mut events: Vec<(u64, bool, usize)> = Vec::new();
    for (i, (_, start, len)) in notes.iter().enumerate() {
        events.push((f(*start), true, i));
        events.push((f(start + len), false, i));
    }
    events.sort_by_key(|(at, on, _)| (*at, *on));
    let total = f(seconds) as usize;
    let mut out = Vec::with_capacity(total);
    let mut buf = vec![StereoFrame::SILENCE; block];
    let (mut next, mut now) = (0, 0u64);
    while out.len() < total {
        while let Some(&(at, on, i)) = events.get(next) {
            if at > now + f(0.5) {
                break;
            }
            let due = u32::try_from(at.saturating_sub(now)).unwrap();
            let note = Note::new(notes[i].0).unwrap();
            if on {
                s.schedule(
                    SungNote {
                        note,
                        velocity: 100,
                        syllable: sylls.get(i).copied(),
                    },
                    due,
                );
            } else {
                s.schedule_off(note, due);
            }
            next += 1;
        }
        let n = block.min(total - out.len());
        s.render(&mut buf[..n]);
        out.extend(buf[..n].iter().map(|x| x.l));
        now += n as u64;
    }
    out
}

fn pitch(x: &[f32], sr: f64) -> f64 {
    // Autocorrelación normalizada; el primer pico cercano al máximo (evita los múltiplos).
    let (lo, hi) = ((sr / 1000.0) as usize, (sr / 60.0) as usize);
    let energy: f32 = x.iter().map(|v| v * v).sum();
    let corr: Vec<f32> = (lo..hi)
        .map(|lag| x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum::<f32>() / energy.max(1e-9))
        .collect();
    let best = corr.iter().copied().fold(f32::MIN, f32::max);
    let mut i = corr.iter().position(|c| *c >= 0.9 * best).unwrap();
    while i + 1 < corr.len() && corr[i + 1] > corr[i] {
        i += 1;
    }
    sr / (lo + i) as f64
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

#[test]
fn synthetic_bank_loads_as_es_vccv() {
    let dir = tempfile::tempdir().unwrap();
    write_synthetic_bank(dir.path()).unwrap();
    let loaded = load_bank(dir.path(), None, "test").unwrap();
    let r = &loaded.report;
    assert_eq!(r.scheme, Some(AliasScheme::EsVccv));
    assert_eq!(r.name, "Sinte Sintética");
    assert!(r.fragments > 150, "{}", r.fragments);
    assert_eq!(r.skipped, 0, "{:?}", r.warnings);
    assert!(r.units.exact > 40, "{:?}", r.units);
}

#[test]
fn sings_in_tune_with_the_bank() {
    let bank = synthetic();
    for (note, want) in [(57u8, 220.0), (64, 329.63), (52, 164.81)] {
        let x = sing(
            Some(Arc::clone(&bank)),
            1.0,
            "ma",
            &[(note, 0.3, 1.0)],
            1.5,
            128,
        );
        let got = pitch(
            &x[(0.6 * 48_000.0) as usize..(1.0 * 48_000.0) as usize],
            48_000.0,
        );
        let cents = 1200.0 * (got / want).log2();
        assert!(cents.abs() < 10.0, "nota {note}: {got} Hz ({cents} cents)");
        assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        assert!(rms(&x[(0.5 * 48_000.0) as usize..(1.0 * 48_000.0) as usize]) > 0.01);
    }
}

#[test]
fn a_new_phrase_does_not_replay_the_previous_vowel() {
    // Dos palabras separadas por un silencio: antes del ataque de la segunda (mientras sube el
    // nivel) no debe volver a sonar la vocal de la primera (ronda de escucha 1 con banco). Sin
    // finales («a-»), como Camila: la última vocal queda sostenida en su reproductor.
    let dir = tempfile::tempdir().unwrap();
    write_synthetic_bank(dir.path()).unwrap();
    let oto = std::fs::read_to_string(dir.path().join("oto.ini")).unwrap();
    let is_ending = |line: &str| {
        line.split_once('=')
            .and_then(|(_, rest)| rest.split(',').next())
            .is_some_and(|alias| alias.ends_with('-'))
    };
    let kept: String = oto
        .lines()
        .filter(|l| !is_ending(l))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(kept.len() < oto.len());
    std::fs::write(dir.path().join("oto.ini"), kept).unwrap();
    let bank = load_bank(dir.path(), None, "test").unwrap().bank;
    let x = sing(
        Some(bank),
        1.0,
        "ma ma",
        &[(57, 0.3, 0.5), (57, 1.6, 0.5)],
        2.4,
        128,
    );
    let at = |t: f64| (t * 48_000.0) as usize;
    let word = rms(&x[at(0.4)..at(0.7)]);
    let before = rms(&x[at(1.42)..at(1.52)]);
    assert!(word > 0.01, "{word}");
    assert!(
        before < word * 0.05,
        "antes del ataque: {before} (palabra {word})"
    );
}

#[test]
fn bank_render_is_deterministic_and_block_independent() {
    let bank = synthetic();
    let notes = [(57, 0.3, 0.4), (59, 0.7, 0.4), (60, 1.1, 0.6)];
    let a = sing(Some(Arc::clone(&bank)), 1.0, "ca-sa-ta", &notes, 2.0, 128);
    let b = sing(Some(Arc::clone(&bank)), 1.0, "ca-sa-ta", &notes, 2.0, 128);
    assert_eq!(a, b);
    for block in [1, 37, 1000] {
        let c = sing(Some(Arc::clone(&bank)), 1.0, "ca-sa-ta", &notes, 2.0, block);
        let first = a.iter().zip(&c).position(|(x, y)| x != y);
        let worst = a
            .iter()
            .zip(&c)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0f32, f32::max);
        assert!(
            first.is_none(),
            "bloques de {block}: primera diferencia en {first:?}, máx {worst}"
        );
    }
}

#[test]
fn without_bank_or_with_formant_engine_nothing_changes() {
    let notes = [(57, 0.3, 0.4), (60, 0.7, 0.6)];
    let formant = sing(None, 0.0, "la lu", &notes, 1.5, 128);
    // ENGINE en banco pero sin banco: formantes.
    assert_eq!(formant, sing(None, 1.0, "la lu", &notes, 1.5, 128));
    // Con banco pero ENGINE en formantes: formantes.
    assert_eq!(
        formant,
        sing(Some(synthetic()), 0.0, "la lu", &notes, 1.5, 128)
    );
}

#[test]
fn garbage_banks_are_rejected_or_warned() {
    let mut files = MemFiles {
        name: "roto".into(),
        ..MemFiles::default()
    };
    files.files.insert(
        "oto.ini".into(),
        b"ka.wav=ka,0,1,1,1,1\n../x.wav=x,0,1,1,1,1\nbasura".to_vec(),
    );
    files
        .files
        .insert("ka.wav".into(), b"no es un wav".to_vec());
    let err = load_from(&files, None, "test").unwrap_err();
    assert_eq!(
        err.to_string(),
        "El banco no tiene ningún fragmento usable."
    );
    let empty = MemFiles::default();
    assert_eq!(
        load_from(&empty, None, "test").unwrap_err().to_string(),
        "La carpeta no tiene ningún oto.ini."
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn random_oto_files_never_panic(text in "\\PC{0,400}", wav in proptest::collection::vec(any::<u8>(), 0..200)) {
        let mut files = MemFiles::default();
        files.files.insert("oto.ini".into(), text.into_bytes());
        files.files.insert("a.wav".into(), wav);
        let _ = load_from(&files, None, "test");
    }

    #[test]
    fn random_lines_on_a_real_wav_never_panic(
        lines in proptest::collection::vec(
            ("[a-z]{1,3}", -500.0f64..2000.0, -10.0f64..500.0, -2000.0f64..2000.0, -10.0f64..800.0, -100.0f64..300.0),
            1..20,
        )
    ) {
        let dir = tempfile::tempdir().unwrap();
        write_synthetic_bank(dir.path()).unwrap();
        let wav = std::fs::read(dir.path().join("ka.wav")).unwrap();
        let mut files = MemFiles::default();
        let oto: String = lines
            .iter()
            .map(|(a, o, c, cut, p, ov)| format!("ka.wav={a},{o},{c},{cut},{p},{ov}\n"))
            .collect();
        files.files.insert("oto.ini".into(), oto.into_bytes());
        files.files.insert("ka.wav".into(), wav);
        if let Ok(loaded) = load_from(&files, None, "test") {
            let x = sing(Some(loaded.bank), 1.0, "ka", &[(57, 0.1, 0.3)], 0.6, 128);
            prop_assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        }
    }
}

/// Carga un banco real del autor (fuera del repositorio): `SINTE_TEST_BANK=<carpeta>`.
#[test]
#[ignore = "necesita un banco real en SINTE_TEST_BANK"]
fn real_bank_report() {
    let Ok(dir) = std::env::var("SINTE_TEST_BANK") else {
        return;
    };
    let loaded = load_bank(std::path::Path::new(&dir), None, "test").unwrap();
    let r = &loaded.report;
    println!(
        "{} · {:?} · {} fragmentos · {} descartados · {} ms · exactos {} sustitutos {} faltan {}",
        r.name,
        r.scheme,
        r.fragments,
        r.skipped,
        r.elapsed_ms,
        r.units.exact,
        r.units.substituted,
        r.units.missing
    );
    println!("sustituciones: {:?}", r.units.substitutions);
    println!("faltan: {:?}", r.units.missing_list);
    for w in r.warnings.iter().take(10) {
        println!("aviso: {w}");
    }
}
