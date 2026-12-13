//! Buffer de audio inmutable del sample (`SampleBuffer`) y errores de carga (`SampleError`).
//!
//! `sinte-core` no lee archivos: recibe los datos ya decodificados y comprueba aquí todas las
//! invariantes («parse, don't validate»). El buffer se comparte como `Arc<SampleBuffer>`.

use crate::constants::{
    MAX_SAMPLE_FRAMES, MAX_SAMPLE_RATE_HZ, MAX_SAMPLE_SECONDS, MIN_SAMPLE_RATE_HZ,
};
use crate::frame::StereoFrame;
use std::fmt;

/// Número de canales del sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channels {
    /// Un canal: suena igual en L y R.
    Mono,
    /// Dos canales entrelazados L, R.
    Stereo,
}

impl Channels {
    /// Número de canales.
    pub const fn count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
        }
    }
}

/// Audio del sample en `f32`, entrelazado y validado.
#[derive(Debug, PartialEq)]
pub struct SampleBuffer {
    channels: Channels,
    sample_rate_hz: u32,
    frames: u32,
    data: Box<[f32]>,
}

impl SampleBuffer {
    /// Valida y crea el buffer. No sabe el nombre del archivo: quien lo llama lo añade con
    /// [`SampleError::new`].
    ///
    /// # Errors
    /// - [`SampleErrorKind::Unsupported`] si la frecuencia está fuera de `8 000..=192 000` Hz.
    /// - [`SampleErrorKind::Truncated`] si `data.len()` no es múltiplo del número de canales.
    /// - [`SampleErrorKind::Empty`] si no hay frames.
    /// - [`SampleErrorKind::TooLong`] si dura más de `MAX_SAMPLE_SECONDS`.
    /// - [`SampleErrorKind::NonFinite`] si algún valor es `NaN` o infinito.
    pub fn new(
        channels: Channels,
        sample_rate_hz: u32,
        data: Box<[f32]>,
    ) -> Result<Self, SampleErrorKind> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(SampleErrorKind::Unsupported {
                detail: format!("frecuencia de {sample_rate_hz} Hz"),
            });
        }
        if !data.len().is_multiple_of(channels.count()) {
            return Err(SampleErrorKind::Truncated);
        }
        let frames = data.len() / channels.count();
        if frames == 0 {
            return Err(SampleErrorKind::Empty);
        }
        let max_frames = u64::from(MAX_SAMPLE_SECONDS) * u64::from(sample_rate_hz);
        let frames = u32::try_from(frames).map_err(|_| SampleErrorKind::TooLong)?;
        if frames > MAX_SAMPLE_FRAMES || u64::from(frames) > max_frames {
            return Err(SampleErrorKind::TooLong);
        }
        if data.iter().any(|x| !x.is_finite()) {
            return Err(SampleErrorKind::NonFinite);
        }
        Ok(Self {
            channels,
            sample_rate_hz,
            frames,
            data,
        })
    }

    /// Frame `index` como estéreo (mono ⇒ el mismo valor en L y R). Fuera de rango ⇒ silencio.
    /// Apto para el hilo de audio.
    pub fn frame(&self, index: usize) -> StereoFrame {
        match self.channels {
            Channels::Mono => self
                .data
                .get(index)
                .map_or(StereoFrame::SILENCE, |&x| StereoFrame::new(x, x)),
            Channels::Stereo => {
                let l = index.checked_mul(2);
                match (
                    l.and_then(|i| self.data.get(i)),
                    l.and_then(|i| self.data.get(i + 1)),
                ) {
                    (Some(&l), Some(&r)) => StereoFrame::new(l, r),
                    _ => StereoFrame::SILENCE,
                }
            }
        }
    }

    /// Número de frames (`1..=MAX_SAMPLE_FRAMES`).
    pub const fn frames(&self) -> u32 {
        self.frames
    }

    /// Frecuencia de muestreo del archivo, en Hz.
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    /// Canales.
    pub const fn channels(&self) -> Channels {
        self.channels
    }
}

/// Motivo por el que un sample no se pudo cargar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SampleErrorKind {
    /// El archivo no existe.
    NotFound,
    /// La ruta no es un archivo.
    NotAFile,
    /// Ocupa más de `MAX_SAMPLE_FILE_BYTES`.
    TooLarge,
    /// Dura más de `MAX_SAMPLE_SECONDS`.
    TooLong,
    /// No tiene audio.
    Empty,
    /// No es un WAV válido.
    NotWav,
    /// Formato WAV no admitido.
    Unsupported {
        /// Qué no se admite (sin rutas).
        detail: String,
    },
    /// Archivo incompleto o dañado.
    Truncated,
    /// Contiene valores no finitos.
    NonFinite,
    /// La ruta no es UTF-8 y no se puede guardar.
    PathNotUtf8,
    /// Error de E/S.
    Io {
        /// Tipo de error (`std::io::ErrorKind` en texto).
        kind: String,
    },
}

/// Error de carga que ve el usuario: el motivo y el nombre del archivo, nunca la ruta
/// (Principio III).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleError {
    /// Nombre del archivo, sin la ruta.
    pub name: String,
    /// Motivo.
    pub kind: SampleErrorKind,
}

impl SampleError {
    /// Error de `kind` para el archivo `name` (solo el nombre, sin la ruta).
    pub fn new(name: impl Into<String>, kind: SampleErrorKind) -> Self {
        Self {
            name: name.into(),
            kind,
        }
    }
}

impl fmt::Display for SampleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = &self.name;
        match &self.kind {
            SampleErrorKind::NotFound => write!(f, "No se encuentra el archivo {name}."),
            SampleErrorKind::NotAFile => write!(f, "{name} no es un archivo."),
            SampleErrorKind::TooLarge => write!(f, "{name} ocupa más de 64 MiB."),
            SampleErrorKind::TooLong => write!(f, "{name} dura más de 60 s."),
            SampleErrorKind::Empty => write!(f, "{name} no tiene audio."),
            SampleErrorKind::NotWav => write!(f, "{name} no es un archivo WAV válido."),
            SampleErrorKind::Unsupported { detail } => write!(
                f,
                "Formato no admitido: {detail} (se admiten WAV PCM de 16, 24 o 32 bits y float \
                 de 32 bits, mono o estéreo, de 8 a 192 kHz)."
            ),
            SampleErrorKind::Truncated => write!(f, "{name} está incompleto o dañado."),
            SampleErrorKind::NonFinite => write!(f, "{name} contiene valores no válidos."),
            SampleErrorKind::PathNotUtf8 => {
                write!(f, "La ruta de {name} no se puede guardar en el preset.")
            }
            SampleErrorKind::Io { kind } => write!(f, "No se pudo leer {name}: {kind}."),
        }
    }
}

impl std::error::Error for SampleError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(values: &[f32]) -> Box<[f32]> {
        values.to_vec().into_boxed_slice()
    }

    #[test]
    fn accepts_mono_and_stereo() {
        let mono = SampleBuffer::new(Channels::Mono, 48_000, data(&[0.1, -0.2, 0.3])).unwrap();
        assert_eq!(mono.frames(), 3);
        assert_eq!(mono.channels(), Channels::Mono);
        assert_eq!(mono.sample_rate_hz(), 48_000);
        assert_eq!(mono.frame(1), StereoFrame::new(-0.2, -0.2));

        let stereo =
            SampleBuffer::new(Channels::Stereo, 44_100, data(&[0.1, 0.2, 0.3, 0.4])).unwrap();
        assert_eq!(stereo.frames(), 2);
        assert_eq!(stereo.frame(0), StereoFrame::new(0.1, 0.2));
        assert_eq!(stereo.frame(1), StereoFrame::new(0.3, 0.4));
    }

    #[test]
    fn out_of_range_frames_are_silent() {
        let mono = SampleBuffer::new(Channels::Mono, 48_000, data(&[0.5])).unwrap();
        assert_eq!(mono.frame(1), StereoFrame::SILENCE);
        assert_eq!(mono.frame(usize::MAX), StereoFrame::SILENCE);
        let stereo = SampleBuffer::new(Channels::Stereo, 48_000, data(&[0.5, 0.5])).unwrap();
        assert_eq!(stereo.frame(1), StereoFrame::SILENCE);
        assert_eq!(stereo.frame(usize::MAX), StereoFrame::SILENCE);
    }

    #[test]
    fn rejects_invalid_data() {
        let new = |channels, rate, values: &[f32]| SampleBuffer::new(channels, rate, data(values));
        assert_eq!(
            new(Channels::Stereo, 48_000, &[0.1, 0.2, 0.3]),
            Err(SampleErrorKind::Truncated)
        );
        assert_eq!(
            new(Channels::Mono, 48_000, &[]),
            Err(SampleErrorKind::Empty)
        );
        assert_eq!(
            new(Channels::Stereo, 48_000, &[]),
            Err(SampleErrorKind::Empty)
        );
        for rate in [0, MIN_SAMPLE_RATE_HZ - 1, MAX_SAMPLE_RATE_HZ + 1] {
            assert!(matches!(
                new(Channels::Mono, rate, &[0.0]),
                Err(SampleErrorKind::Unsupported { .. })
            ));
        }
        assert!(new(Channels::Mono, MIN_SAMPLE_RATE_HZ, &[0.0]).is_ok());
        assert!(new(Channels::Mono, MAX_SAMPLE_RATE_HZ, &[0.0]).is_ok());
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(
                new(Channels::Mono, 48_000, &[0.0, bad]),
                Err(SampleErrorKind::NonFinite)
            );
        }
    }

    #[test]
    fn rejects_samples_longer_than_the_limit() {
        let rate = MIN_SAMPLE_RATE_HZ;
        let limit = usize::try_from(MAX_SAMPLE_SECONDS * rate).unwrap();
        assert!(SampleBuffer::new(Channels::Mono, rate, vec![0.0; limit].into()).is_ok());
        assert_eq!(
            SampleBuffer::new(Channels::Mono, rate, vec![0.0; limit + 1].into()),
            Err(SampleErrorKind::TooLong)
        );
    }

    #[test]
    fn messages_name_the_file_not_the_path() {
        let error = SampleError::new("kick.wav", SampleErrorKind::NotFound);
        assert_eq!(error.to_string(), "No se encuentra el archivo kick.wav.");
        let error = SampleError::new(
            "x.wav",
            SampleErrorKind::Unsupported {
                detail: "PCM de 8 bits".into(),
            },
        );
        assert!(
            error
                .to_string()
                .starts_with("Formato no admitido: PCM de 8 bits")
        );
    }
}
