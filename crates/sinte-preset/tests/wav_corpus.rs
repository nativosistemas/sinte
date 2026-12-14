//! Corpus de WAV válidos y malformados (contrato `sample-loading.md`, T029–T031).
//!
//! Los archivos pequeños están versionados en `tests/fixtures/wav/`; los de límite se generan en
//! un `tempdir`.
//!
//! Reserva acotada (T030): el repositorio no tiene contador de reservas (un `GlobalAlloc` de
//! prueba exige `unsafe`, que el Principio III prohíbe). Se comprueba con un lector que cuenta los
//! bytes leídos: el rechazo llega antes de leer los datos y, por tanto, antes de la única reserva
//! (`Vec::with_capacity` en `read_samples`), que solo ocurre con datos que caben en el archivo.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use proptest::prelude::*;
use sinte_core::sampler::{Channels, SampleErrorKind};
use sinte_preset::sampler::wav::{read_path, read_wav};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/wav")
        .join(name)
}

fn spec(channels: u16, rate: u32, bits: u16, format: hound::SampleFormat) -> hound::WavSpec {
    hound::WavSpec {
        channels,
        sample_rate: rate,
        bits_per_sample: bits,
        sample_format: format,
    }
}

fn int(channels: u16, rate: u32, bits: u16) -> hound::WavSpec {
    spec(channels, rate, bits, hound::SampleFormat::Int)
}

fn write_i32(spec: hound::WavSpec, samples: impl IntoIterator<Item = i32>) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    let mut w = hound::WavWriter::new(&mut bytes, spec).unwrap();
    for s in samples {
        w.write_sample(s).unwrap();
    }
    w.finalize().unwrap();
    bytes.into_inner()
}

fn write_f32(rate: u32, samples: &[f32]) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    let mut w =
        hound::WavWriter::new(&mut bytes, spec(1, rate, 32, hound::SampleFormat::Float)).unwrap();
    for s in samples {
        w.write_sample(*s).unwrap();
    }
    w.finalize().unwrap();
    bytes.into_inner()
}

fn kind_of(bytes: &[u8]) -> Result<u32, SampleErrorKind> {
    read_wav(Cursor::new(bytes), bytes.len() as u64, "x.wav")
        .map(|b| b.frames())
        .map_err(|e| e.kind)
}

fn kind_of_path(path: &Path) -> SampleErrorKind {
    read_path(path).unwrap_err().kind
}

fn is_unsupported(kind: &SampleErrorKind) -> bool {
    matches!(kind, SampleErrorKind::Unsupported { .. })
}

/// Lector que cuenta los bytes que entrega.
struct Counting<R> {
    inner: R,
    read: u64,
}

impl<R: Read> Read for Counting<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.read += n as u64;
        Ok(n)
    }
}

#[test]
fn every_supported_format_round_trips_exactly() {
    for channels in [1_u16, 2] {
        for rate in [8_000, 44_100, 48_000, 192_000] {
            for bits in [16_u16, 24, 32] {
                let full = 1_i64 << (bits - 1);
                let values = [0_i64, 1, -1, full - 1, -full, full / 2];
                let bytes = write_i32(
                    int(channels, rate, bits),
                    values.iter().map(|v| i32::try_from(*v).unwrap()),
                );
                let buffer = read_wav(Cursor::new(&bytes), bytes.len() as u64, "x.wav").unwrap();
                assert_eq!(buffer.sample_rate_hz(), rate);
                let expected = if channels == 1 {
                    Channels::Mono
                } else {
                    Channels::Stereo
                };
                assert_eq!(buffer.channels(), expected);
                let mut read = Vec::new();
                for i in 0..buffer.frames() as usize {
                    let f = buffer.frame(i);
                    read.push(f.l);
                    if channels == 2 {
                        read.push(f.r);
                    }
                }
                for (got, want) in read.iter().zip(values) {
                    // Exacto: `v / 2^(bits−1)` es representable en f32 para estos valores.
                    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                    let want = (want as f64 / full as f64) as f32;
                    assert!(
                        (got - want).abs() <= f32::EPSILON,
                        "{bits} bits: {got} ≠ {want}"
                    );
                }
            }
            let floats = [0.0_f32, 0.25, -1.5, 1.0];
            let buffer = kind_of(&write_f32(rate, &floats));
            assert_eq!(buffer, Ok(4));
        }
    }
}

#[test]
fn zero_frames_is_empty() {
    assert_eq!(
        kind_of(&write_i32(int(1, 48_000, 16), [])),
        Err(SampleErrorKind::Empty)
    );
}

#[test]
fn one_frame_over_sixty_seconds_is_too_long() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("largo.wav");
    let frames = 60 * 8_000;
    fs::write(&path, write_i32(int(1, 8_000, 16), (0..=frames).map(|_| 0))).unwrap();
    assert_eq!(kind_of_path(&path), SampleErrorKind::TooLong);
    // Exactamente 60 s se admite.
    fs::write(&path, write_i32(int(1, 8_000, 16), (0..frames).map(|_| 0))).unwrap();
    assert_eq!(read_path(&path).unwrap().frames(), 480_000);
}

#[test]
fn files_over_64_mib_are_too_large_without_reading() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("enorme.wav");
    let file = fs::File::create(&path).unwrap();
    file.set_len(64 * 1024 * 1024 + 1).unwrap();
    assert_eq!(kind_of_path(&path), SampleErrorKind::TooLarge);
    let mut reader = Counting {
        inner: fs::File::open(&path).unwrap(),
        read: 0,
    };
    let error = read_wav(&mut reader, 64 * 1024 * 1024 + 1, "enorme.wav").unwrap_err();
    assert_eq!(error.kind, SampleErrorKind::TooLarge);
    assert_eq!(
        reader.read, 0,
        "no se lee nada de un archivo demasiado grande"
    );
}

#[test]
fn a_header_declaring_2_gib_in_1_kib_is_truncated_before_reading_data() {
    let bytes = fs::read(fixture("declares-2gib.wav")).unwrap();
    assert_eq!(bytes.len(), 1024);
    let mut reader = Counting {
        inner: Cursor::new(&bytes),
        read: 0,
    };
    let error = read_wav(&mut reader, 1024, "declares-2gib.wav").unwrap_err();
    assert_eq!(error.kind, SampleErrorKind::Truncated);
    // Solo la cabecera (y como mucho un búfer interno): nunca los datos declarados.
    assert!(reader.read <= 64 * 1024, "leídos {} bytes", reader.read);
    assert_eq!(
        kind_of_path(&fixture("declares-2gib.wav")),
        SampleErrorKind::Truncated
    );
}

#[test]
fn a_data_chunk_cut_short_is_truncated() {
    let mut bytes = write_i32(int(1, 48_000, 16), (0..100).map(|_| 0));
    bytes.truncate(bytes.len() - 10);
    assert_eq!(kind_of(&bytes), Err(SampleErrorKind::Truncated));
}

#[test]
fn unsupported_formats_are_rejected() {
    let cases = [
        write_i32(int(1, 48_000, 8), [0, 1, 2]),
        write_i32(int(3, 48_000, 16), [0, 1, 2]),
        write_i32(int(1, 4_000, 16), [0, 1, 2]),
        write_i32(int(1, 384_000, 16), [0, 1, 2]),
    ];
    for bytes in &cases {
        let kind = kind_of(bytes).unwrap_err();
        assert!(is_unsupported(&kind), "{kind:?}");
    }
    for name in ["float64.wav", "adpcm.wav"] {
        let kind = kind_of_path(&fixture(name));
        assert!(is_unsupported(&kind), "{name}: {kind:?}");
    }
}

#[test]
fn other_files_are_not_wav() {
    for name in ["text.wav", "json.wav", "png.wav", "empty.wav"] {
        assert_eq!(
            kind_of_path(&fixture(name)),
            SampleErrorKind::NotWav,
            "{name}"
        );
    }
}

#[test]
fn non_finite_floats_are_rejected() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            kind_of(&write_f32(48_000, &[0.0, bad, 0.0])),
            Err(SampleErrorKind::NonFinite)
        );
    }
}

#[test]
fn a_directory_is_not_a_file() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(kind_of_path(dir.path()), SampleErrorKind::NotAFile);
}

/// Cabecera RIFF/WAVE válida (PCM 16 bits mono 48 kHz) con `len` bytes de datos declarados.
fn header(declared: u32) -> Vec<u8> {
    let mut h = Vec::new();
    h.extend_from_slice(b"RIFF");
    h.extend_from_slice(&(36 + declared).to_le_bytes());
    h.extend_from_slice(b"WAVEfmt ");
    h.extend_from_slice(&16_u32.to_le_bytes());
    for v in [1_u16, 1] {
        h.extend_from_slice(&v.to_le_bytes());
    }
    for v in [48_000_u32, 96_000] {
        h.extend_from_slice(&v.to_le_bytes());
    }
    for v in [2_u16, 16] {
        h.extend_from_slice(&v.to_le_bytes());
    }
    h.extend_from_slice(b"data");
    h.extend_from_slice(&declared.to_le_bytes());
    h
}

proptest! {
    #[test]
    fn random_bytes_never_panic(
        body in proptest::collection::vec(any::<u8>(), 0..4_096),
        with_header in any::<bool>(),
        declared in any::<u32>(),
    ) {
        let mut bytes = if with_header { header(declared) } else { Vec::new() };
        bytes.extend_from_slice(&body);
        // `Ok` o `Err`: lo único que no puede pasar es un panic.
        let _ = kind_of(&bytes);
    }
}
