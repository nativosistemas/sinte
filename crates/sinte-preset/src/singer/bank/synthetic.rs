//! Banco sintético ES VCCV generado con el motor de formantes de la spec 022 (research R11): sirve
//! a los tests y a las demos sin incluir bancos de terceros. Es una voz de formantes en fragmentos:
//! no busca sonar mejor que el motor de formantes, sino ejercitar todo el camino del banco.

use sinte_core::SampleRate;
use sinte_core::constants::SINGER_CONTROL_FRAMES;
use sinte_core::singer::{FormantBackend, Phone, PhonePart, VoiceBackend, VoiceFrame};
use std::fmt::Write as _;
use std::io;
use std::path::Path;

/// Frecuencia de los WAV del banco sintético.
pub const SYNTHETIC_RATE_HZ: u32 = 44_100;
/// Altura grabada.
pub const SYNTHETIC_F0_HZ: f64 = 220.0;

const CONSONANTS: [(Phone, &str); 10] = [
    (Phone::P, "p"),
    (Phone::T, "t"),
    (Phone::K, "k"),
    (Phone::B, "b"),
    (Phone::D, "d"),
    (Phone::M, "m"),
    (Phone::N, "n"),
    (Phone::L, "l"),
    (Phone::S, "s"),
    (Phone::Tap, "r"),
];
const VOWELS: [(Phone, &str); 5] = [
    (Phone::A, "a"),
    (Phone::E, "e"),
    (Phone::I, "i"),
    (Phone::O, "o"),
    (Phone::U, "u"),
];

/// Partes de un fonema: oclusivas con oclusión y explosión.
fn parts(phone: Phone) -> Vec<(Phone, PhonePart, f32)> {
    let closure = phone.closure_ms();
    if closure > 0.0 {
        vec![
            (phone, PhonePart::Closure, closure),
            (
                phone,
                PhonePart::Release,
                (phone.nominal_ms() - closure).max(10.0),
            ),
        ]
    } else {
        vec![(phone, PhonePart::Steady, phone.nominal_ms().max(40.0))]
    }
}

/// Renderiza una secuencia de tramos `(fonema, parte, ms)`; `None` = silencio.
fn render(segments: &[(Option<(Phone, PhonePart)>, f32)]) -> Vec<f32> {
    let Ok(rate) = SampleRate::for_render(SYNTHETIC_RATE_HZ) else {
        return Vec::new();
    };
    let mut backend = FormantBackend::new(rate);
    let mut out = Vec::new();
    let mut previous = (Phone::A, PhonePart::Steady);
    let mut block = [0.0f32; SINGER_CONTROL_FRAMES];
    for (segment, ms) in segments {
        let frames = rate.samples_for_ms(*ms) as usize;
        let blocks = frames.div_ceil(SINGER_CONTROL_FRAMES);
        let current = segment.unwrap_or(previous);
        for b in 0..blocks {
            // Rampa de 40 ms hacia el fonema nuevo.
            let ramp = u16::try_from(rate.samples_for_ms(40.0).max(1)).unwrap_or(u16::MAX);
            let done = u16::try_from(b * SINGER_CONTROL_FRAMES)
                .unwrap_or(u16::MAX)
                .min(ramp);
            let t = f32::from(done) / f32::from(ramp);
            let frame = VoiceFrame {
                from: previous,
                to: current,
                blend: t.min(1.0),
                level_blend: (t * 4.0).min(1.0),
                f0_hz: SYNTHETIC_F0_HZ,
                level: if segment.is_some() { 0.9 } else { 0.0 },
                ..VoiceFrame::SILENCE
            };
            backend.render(&frame, &mut block);
            out.extend_from_slice(&block);
        }
        previous = current;
    }
    out
}

fn write_wav(path: &Path, samples: &[f32]) -> io::Result<()> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SYNTHETIC_RATE_HZ,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).map_err(io::Error::other)?;
    for s in samples {
        // Muestra acotada a [-1, 1]: cabe en i16.
        #[allow(clippy::cast_possible_truncation)]
        let v = (s.clamp(-1.0, 1.0) * 32_000.0) as i16;
        w.write_sample(v).map_err(io::Error::other)?;
    }
    w.finalize().map_err(io::Error::other)
}

fn ms(samples: usize) -> f32 {
    // Largos chicos: exactos en f32.
    #[allow(clippy::cast_precision_loss)]
    let v = samples as f32 * 1000.0 / SYNTHETIC_RATE_HZ as f32;
    v
}

/// Escribe el banco sintético en `dir` (WAV y `oto.ini` ES VCCV, `character.txt`).
///
/// # Errors
/// Error de E/S.
#[allow(clippy::too_many_lines)] // una tabla de grabaciones, lineal
pub fn write_synthetic_bank(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut oto = String::new();
    let silence = 40.0;
    let vowel_ms = 350.0;
    for (c, cs) in CONSONANTS {
        for (v, vs) in VOWELS {
            let mut seq = vec![(None, silence)];
            let cons_ms: f32 = parts(c).iter().map(|p| p.2).sum();
            seq.extend(
                parts(c)
                    .into_iter()
                    .map(|(p, part, d)| (Some((p, part)), d)),
            );
            seq.push((Some((v, PhonePart::Steady)), vowel_ms));
            let x = render(&seq);
            let name = format!("{cs}{vs}.wav");
            write_wav(&dir.join(&name), &x)?;
            let pre = silence + cons_ms;
            let total = ms(x.len()) - 5.0;
            for alias in [format!("-{cs}{vs}"), format!("{cs}{vs}")] {
                let _ = writeln!(
                    oto,
                    "{name}={alias},0,{:.0},-{total:.0},{pre:.0},15",
                    pre + 30.0
                );
            }
        }
    }
    for (v, vs) in VOWELS {
        for (c, cs) in CONSONANTS {
            let mut seq = vec![(Some((v, PhonePart::Steady)), 300.0)];
            let cons: Vec<_> = parts(c);
            let cons_ms: f32 = cons.iter().map(|p| p.2).sum();
            seq.extend(cons.into_iter().map(|(p, part, d)| (Some((p, part)), d)));
            seq.push((None, 40.0));
            let x = render(&seq);
            let name = format!("{vs}_{cs}.wav");
            write_wav(&dir.join(&name), &x)?;
            let _ = writeln!(
                oto,
                "{name}={vs} {cs},100,{:.0},-{:.0},200,30",
                200.0 + cons_ms * 0.5,
                200.0 + cons_ms
            );
        }
        // Final: vocal y silencio.
        let x = render(&[(Some((v, PhonePart::Steady)), 300.0), (None, 120.0)]);
        let name = format!("{vs}_fin.wav");
        write_wav(&dir.join(&name), &x)?;
        let _ = writeln!(oto, "{name}={vs}-,100,220,-310,200,30");
        // Vocal tras vocal y vocal inicial.
        for (w, ws) in VOWELS {
            let x = render(&[
                (Some((v, PhonePart::Steady)), 300.0),
                (Some((w, PhonePart::Steady)), 300.0),
            ]);
            let name = format!("{vs}_{ws}.wav");
            write_wav(&dir.join(&name), &x)?;
            let _ = writeln!(oto, "{name}={vs} {ws},100,260,-480,200,30");
        }
        let x = render(&[(None, silence), (Some((v, PhonePart::Steady)), vowel_ms)]);
        let name = format!("{vs}.wav");
        write_wav(&dir.join(&name), &x)?;
        let _ = writeln!(oto, "{name}=- {vs},0,70,-380,{silence:.0},10");
    }
    std::fs::write(dir.join("oto.ini"), oto)?;
    std::fs::write(
        dir.join("character.txt"),
        "name=Sinte Sintética\nauthor=Sinte (licencia del repositorio)\n",
    )
}
