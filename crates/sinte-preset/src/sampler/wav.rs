//! Lectura y validación de archivos WAV (research R3, contrato `sample-loading.md`).
//!
//! Orden: tamaño del descriptor abierto → cabecera → formato → duración declarada y datos que
//! caben en el archivo → reserva acotada → lectura muestra a muestra. Ninguna entrada provoca un
//! panic ni una reserva mayor que `MAX_SAMPLE_FRAMES × 2 × 4` bytes.

use super::factory::FactorySample;
use sinte_core::constants::{
    MAX_SAMPLE_FILE_BYTES, MAX_SAMPLE_RATE_HZ, MAX_SAMPLE_SECONDS, MIN_SAMPLE_RATE_HZ,
};
use sinte_core::sampler::{Channels, SampleBuffer, SampleError, SampleErrorKind};
use std::cell::Cell;
use std::fs;
use std::io::{Cursor, ErrorKind, Read};
use std::path::Path;

/// Nombre que se muestra de una ruta: el nombre del archivo, nunca la ruta (Principio III).
pub fn display_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// Lee y valida un WAV de `file_len` bytes desde `reader`. `name` solo se usa en los errores.
///
/// # Errors
/// [`SampleError`] con el motivo (formato no admitido, truncado, demasiado largo…).
pub fn read_wav<R: Read>(
    reader: R,
    file_len: u64,
    name: &str,
) -> Result<SampleBuffer, SampleError> {
    let error = |kind| SampleError::new(name, kind);
    if file_len > MAX_SAMPLE_FILE_BYTES {
        return Err(error(SampleErrorKind::TooLarge));
    }
    // Nunca se lee más allá del tamaño declarado del archivo; el contador dice cuánto ocupa la
    // cabecera para saber qué parte del archivo queda para los datos.
    let read = Cell::new(0);
    let mut counted = Counting {
        inner: reader.take(file_len),
        read: &read,
        prefix: [0; PREFIX_BYTES],
    };
    let wav = match hound::WavReader::new(&mut counted) {
        Ok(wav) => wav,
        Err(e) => {
            let seen = usize::try_from(read.get()).map_or(PREFIX_BYTES, |n| n.min(PREFIX_BYTES));
            let prefix = counted.prefix.get(..seen).unwrap_or_default();
            return Err(error(map_header(e, file_len, prefix)));
        }
    };
    let header_len = read.get();
    read_body(wav, file_len.saturating_sub(header_len)).map_err(error)
}

/// Valida el formato y la duración declarados y lee los datos (que ocupan como mucho
/// `data_room` bytes del archivo).
fn read_body<R: Read>(
    mut wav: hound::WavReader<R>,
    data_room: u64,
) -> Result<SampleBuffer, SampleErrorKind> {
    let spec = wav.spec();
    let channels = match spec.channels {
        1 => Channels::Mono,
        2 => Channels::Stereo,
        n => return Err(unsupported(format!("{n} canales"))),
    };
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&spec.sample_rate) {
        return Err(unsupported(format!(
            "frecuencia de {} Hz",
            spec.sample_rate
        )));
    }
    let bytes_per_sample = match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Int, 16) => 2,
        (hound::SampleFormat::Int, 24) => 3,
        (hound::SampleFormat::Int | hound::SampleFormat::Float, 32) => 4,
        (hound::SampleFormat::Int, bits) => {
            return Err(unsupported(format!("PCM de {bits} bits")));
        }
        (hound::SampleFormat::Float, bits) => {
            return Err(unsupported(format!("float de {bits} bits")));
        }
    };
    let frames = wav.duration();
    if frames == 0 {
        return Err(SampleErrorKind::Empty);
    }
    let samples = u64::from(frames) * u64::from(spec.channels);
    // Los datos declarados tienen que caber en el archivo antes de reservar nada.
    if samples * bytes_per_sample > data_room {
        return Err(SampleErrorKind::Truncated);
    }
    if u64::from(frames) > u64::from(MAX_SAMPLE_SECONDS) * u64::from(spec.sample_rate) {
        return Err(SampleErrorKind::TooLong);
    }
    let capacity = usize::try_from(samples).map_err(|_| SampleErrorKind::TooLong)?;
    let data = read_samples(&mut wav, spec, capacity)?;
    SampleBuffer::new(channels, spec.sample_rate, data.into_boxed_slice())
}

/// Bytes iniciales que se guardan para explicar un error de cabecera.
const PREFIX_BYTES: usize = 64;

/// Lector que cuenta los bytes que entrega y guarda los primeros `PREFIX_BYTES`.
struct Counting<'a, R> {
    inner: R,
    read: &'a Cell<u64>,
    prefix: [u8; PREFIX_BYTES],
}

impl<R: Read> Read for Counting<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        let start = self.read.get();
        if let Ok(start) = usize::try_from(start)
            && let Some(room) = self.prefix.get_mut(start..)
        {
            for (slot, byte) in room.iter_mut().zip(buf.iter().take(n)) {
                *slot = *byte;
            }
        }
        self.read.set(start + n as u64);
        Ok(n)
    }
}

/// Lee `capacity` muestras ya acotadas y las convierte a `f32`.
fn read_samples<R: Read>(
    wav: &mut hound::WavReader<R>,
    spec: hound::WavSpec,
    capacity: usize,
) -> Result<Vec<f32>, SampleErrorKind> {
    let mut data = Vec::with_capacity(capacity);
    match spec.sample_format {
        hound::SampleFormat::Float => {
            for sample in wav.samples::<f32>().take(capacity) {
                data.push(sample.map_err(map_hound)?);
            }
        }
        hound::SampleFormat::Int if spec.bits_per_sample == 16 => {
            for sample in wav.samples::<i16>().take(capacity) {
                data.push(f32::from(sample.map_err(map_hound)?) / 32_768.0);
            }
        }
        hound::SampleFormat::Int => {
            let scale = int_scale(spec.bits_per_sample);
            for sample in wav.samples::<i32>().take(capacity) {
                data.push(int_to_f32(sample.map_err(map_hound)?, scale));
            }
        }
    }
    if data.len() == capacity {
        Ok(data)
    } else {
        Err(SampleErrorKind::Truncated)
    }
}

/// `2^(bits − 1)` para 24 y 32 bits.
fn int_scale(bits: u16) -> f64 {
    2f64.powi(i32::from(bits) - 1)
}

/// Entero de 24 o 32 bits a `f32` (único cast de la lectura: `i32 → f64` es exacto y el cociente
/// está en `[-1, 1]`, que `f32` representa con la precisión de la mantisa).
fn int_to_f32(sample: i32, scale: f64) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let value = (f64::from(sample) / scale) as f32;
    value
}

fn unsupported(detail: String) -> SampleErrorKind {
    SampleErrorKind::Unsupported { detail }
}

/// Tamaño mínimo de una cabecera RIFF/WAVE: un archivo más corto no es un WAV.
const RIFF_HEADER_BYTES: u64 = 12;

/// Códigos de formato admitidos: PCM, IEEE float y `WAVE_FORMAT_EXTENSIBLE`.
const SUPPORTED_FORMAT_TAGS: [u16; 3] = [0x0001, 0x0003, 0xFFFE];

/// Código de formato del primer bloque `fmt ` de la cabecera, si está en `prefix`.
fn format_tag(prefix: &[u8]) -> Option<u16> {
    if prefix.get(..4)? != b"RIFF" || prefix.get(8..12)? != b"WAVE" {
        return None;
    }
    let at = prefix.windows(4).position(|w| w == b"fmt ")?;
    match prefix.get(at + 8..at + 10)? {
        &[low, high] => Some(u16::from_le_bytes([low, high])),
        _ => None,
    }
}

/// Traduce los errores de `hound` al leer la cabecera. `prefix` son los primeros bytes leídos:
/// un WAV con una codificación no admitida (ADPCM, µ-law…) puede fallar antes en `hound` por
/// una comprobación genérica, pero es «no admitido», no «no es un WAV».
fn map_header(error: hound::Error, file_len: u64, prefix: &[u8]) -> SampleErrorKind {
    if let Some(tag) = format_tag(prefix)
        && !SUPPORTED_FORMAT_TAGS.contains(&tag)
    {
        return unsupported(format!("codificación {tag:#06x}"));
    }
    match error {
        hound::Error::IoError(_) if file_len < RIFF_HEADER_BYTES => SampleErrorKind::NotWav,
        // `hound` rechaza con un error de formato los float distintos de 32 bits, los PCM de 8
        // bits en `WAVEFORMATEX` y las codificaciones de menos de un byte (ADPCM de 4 bits): son
        // WAV válidos que no se admiten.
        hound::Error::FormatError(
            detail @ ("bits per sample is not 32"
            | "bits per sample is not 8 or 16"
            | "bits per sample is not a multiple of 8"),
        ) => unsupported(detail.into()),
        other => map_hound(other),
    }
}

/// Traduce los errores de `hound` a motivos del usuario. `hound` informa del fin de archivo
/// prematuro como un error de E/S genérico: cualquier error de E/S al leer un archivo ya abierto
/// es un archivo truncado.
fn map_hound(error: hound::Error) -> SampleErrorKind {
    match error {
        hound::Error::IoError(e)
            if matches!(e.kind(), ErrorKind::UnexpectedEof | ErrorKind::Other) =>
        {
            SampleErrorKind::Truncated
        }
        hound::Error::IoError(e) => SampleErrorKind::Io {
            kind: e.kind().to_string(),
        },
        hound::Error::FormatError(_) => SampleErrorKind::NotWav,
        hound::Error::TooWide | hound::Error::InvalidSampleFormat => {
            unsupported("tamaño de muestra".into())
        }
        hound::Error::UnfinishedSample => SampleErrorKind::Truncated,
        hound::Error::Unsupported => unsupported("codificación".into()),
    }
}

/// Decodifica un sample de fábrica (incrustado con `include_bytes!`).
///
/// # Errors
/// [`SampleError`] solo si el WAV incrustado estuviera dañado.
pub fn load_factory(sample: FactorySample) -> Result<SampleBuffer, SampleError> {
    let bytes = sample.bytes();
    let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    read_wav(Cursor::new(bytes), len, sample.file_name())
}

/// Abre `path` y lee el WAV. El tamaño se toma del descriptor ya abierto (sin carrera
/// comprobar/usar, como `library::load_path`).
///
/// # Errors
/// [`SampleError`] con el nombre del archivo (nunca la ruta).
pub fn read_path(path: &Path) -> Result<SampleBuffer, SampleError> {
    let name = display_name(path);
    let error = |kind| SampleError::new(name.as_str(), kind);
    let file = fs::File::open(path).map_err(|e| match e.kind() {
        ErrorKind::NotFound => error(SampleErrorKind::NotFound),
        // En Windows abrir un directorio falla con «acceso denegado».
        _ if path.is_dir() => error(SampleErrorKind::NotAFile),
        kind => error(SampleErrorKind::Io {
            kind: kind.to_string(),
        }),
    })?;
    let metadata = file.metadata().map_err(|e| {
        error(SampleErrorKind::Io {
            kind: e.kind().to_string(),
        })
    })?;
    if !metadata.is_file() {
        return Err(error(SampleErrorKind::NotAFile));
    }
    read_wav(std::io::BufReader::new(file), metadata.len(), &name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// WAV en memoria con `hound`.
    fn write<S: hound::Sample + Copy>(spec: hound::WavSpec, samples: &[S]) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(&mut bytes, spec).unwrap();
        for s in samples {
            writer.write_sample(*s).unwrap();
        }
        writer.finalize().unwrap();
        bytes.into_inner()
    }

    fn spec(channels: u16, rate: u32, bits: u16, format: hound::SampleFormat) -> hound::WavSpec {
        hound::WavSpec {
            channels,
            sample_rate: rate,
            bits_per_sample: bits,
            sample_format: format,
        }
    }

    fn read(bytes: &[u8]) -> Result<SampleBuffer, SampleError> {
        read_wav(Cursor::new(bytes), bytes.len() as u64, "x.wav")
    }

    const RATES: [u32; 4] = [8_000, 44_100, 48_000, 192_000];

    #[test]
    fn reads_every_supported_format() {
        for channels in [1_u16, 2] {
            for rate in RATES {
                let ch = if channels == 1 {
                    Channels::Mono
                } else {
                    Channels::Stereo
                };
                // PCM 16.
                let ints: Vec<i16> = vec![0, 16_384, -32_768, 32_767, -16_384, 1];
                let b = read(&write(
                    spec(channels, rate, 16, hound::SampleFormat::Int),
                    &ints,
                ))
                .unwrap();
                assert_eq!((b.channels(), b.sample_rate_hz()), (ch, rate));
                assert_eq!(b.frames(), 6 / u32::from(channels));
                let first = b.frame(0);
                let second = b.frame(1);
                if channels == 1 {
                    assert!((second.l - 0.5).abs() < 1e-6);
                } else {
                    assert!((first.r - 0.5).abs() < 1e-6);
                    assert!((second.l + 1.0).abs() < 1e-6);
                }
                // PCM 24 y 32.
                for bits in [24_u16, 32] {
                    let half = 1_i32 << (bits - 2);
                    let ints = vec![0, half, -half * 2, -half, 7, 0];
                    let b = read(&write(
                        spec(channels, rate, bits, hound::SampleFormat::Int),
                        &ints,
                    ))
                    .unwrap();
                    assert_eq!(b.frames(), 6 / u32::from(channels));
                    let f = if channels == 1 {
                        b.frame(1).l
                    } else {
                        b.frame(0).r
                    };
                    assert!((f - 0.5).abs() < 1e-6, "{bits} bits: {f}");
                }
                // Float 32.
                let floats = vec![0.0_f32, 0.25, -1.5, 1.0, 0.5, -0.5];
                let b = read(&write(
                    spec(channels, rate, 32, hound::SampleFormat::Float),
                    &floats,
                ))
                .unwrap();
                let f = if channels == 1 {
                    b.frame(2).l
                } else {
                    b.frame(1).l
                };
                assert!((f + 1.5).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn read_path_uses_the_file_name_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kick.wav");
        fs::write(
            &path,
            write(spec(1, 48_000, 16, hound::SampleFormat::Int), &[1_i16; 64]),
        )
        .unwrap();
        assert_eq!(read_path(&path).unwrap().frames(), 64);
        let missing = read_path(&dir.path().join("nada.wav")).unwrap_err();
        assert_eq!(missing.kind, SampleErrorKind::NotFound);
        assert_eq!(missing.name, "nada.wav");
        assert_eq!(
            read_path(dir.path()).unwrap_err().kind,
            SampleErrorKind::NotAFile
        );
    }
}
