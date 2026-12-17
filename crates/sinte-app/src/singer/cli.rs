//! Contrato de línea de comandos de `sinte-voz` (`specs/022-sinte-voz/contracts/cli.md`).
//! Mismas opciones globales y de `play` que `sinte`.

use crate::cli::{LogFormat, LogLevel, PlayArgs, sample_rate, tail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use sinte_core::singer::Dialect;
use std::path::PathBuf;

/// Voz cantada: canta una letra en español sobre una melodía.
#[derive(Debug, Parser)]
#[command(
    name = "sinte-voz",
    version,
    about = "Sinte Voz: voz cantada por síntesis de formantes, escrita en Rust"
)]
pub struct SingerCli {
    /// Formato de los logs en stderr.
    #[arg(long, value_enum, default_value_t = LogFormat::Pretty, global = true)]
    pub log_format: LogFormat,
    /// Nivel de log si `RUST_LOG` no está definido.
    #[arg(long, value_enum, default_value_t = LogLevel::Info, global = true)]
    pub log_level: LogLevel,
    /// Comando (por defecto `play`).
    #[command(subcommand)]
    pub command: Option<SingerCommand>,
}

/// Subcomandos.
#[derive(Debug, Subcommand)]
pub enum SingerCommand {
    /// Abre el panel y el audio en tiempo real.
    Play(SingerPlayArgs),
    /// Canta una partitura con letra y la escribe como WAV estéreo f32 (sin audio ni pantalla).
    Render(SingerRenderArgs),
    /// Muestra cómo se silabea y se pronuncia una letra (o una partitura).
    Phonemes(PhonemesArgs),
    /// Lista los presets de fábrica y de usuario.
    Presets,
    /// Lista dispositivos de salida de audio y puertos MIDI de entrada.
    Devices,
}

impl SingerCommand {
    /// Nombre estable del comando para logs.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Play(_) => "play",
            Self::Render(_) => "render",
            Self::Phonemes(_) => "phonemes",
            Self::Presets => "presets",
            Self::Devices => "devices",
        }
    }
}

/// Dialecto en la línea de comandos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DialectArg {
    /// Seseo y yeísmo con [ʝ].
    Neutro,
    /// Seseo y yeísmo con [ʒ].
    Rioplatense,
}

impl From<DialectArg> for Dialect {
    fn from(d: DialectArg) -> Self {
        match d {
            DialectArg::Neutro => Self::Neutro,
            DialectArg::Rioplatense => Self::Rioplatense,
        }
    }
}

/// Argumentos de `play`.
#[derive(Debug, Clone, Default, Args)]
pub struct SingerPlayArgs {
    /// Opciones comunes del modo en vivo.
    #[command(flatten)]
    pub play: PlayArgs,
    /// Preset inicial: de fábrica, de usuario o ruta a un `.json` (por defecto «Init»).
    #[arg(long)]
    pub preset: Option<String>,
    /// Letra inicial.
    #[arg(long)]
    pub lyric: Option<String>,
}

/// Argumentos de `render`.
#[derive(Debug, Clone, Args)]
pub struct SingerRenderArgs {
    /// Partitura (`sinte-voz-score`).
    pub score: PathBuf,
    /// Archivo WAV de salida.
    pub output: PathBuf,
    /// Preset que reemplaza el sonido de la partitura.
    #[arg(long)]
    pub preset: Option<String>,
    /// Dialecto que reemplaza el de la partitura.
    #[arg(long, value_enum)]
    pub dialect: Option<DialectArg>,
    /// Segundos extra tras el final (0–30).
    #[arg(long, default_value_t = 2.0, value_parser = tail)]
    pub tail: f32,
    /// Frecuencia de muestreo (44100, 48000, 88200 o 96000).
    #[arg(long, default_value_t = 48_000, value_parser = sample_rate)]
    pub sample_rate: u32,
    /// Sobrescribe la salida si existe.
    #[arg(long)]
    pub force: bool,
}

/// Argumentos de `phonemes`.
#[derive(Debug, Clone, Args)]
pub struct PhonemesArgs {
    /// Letra que se analiza.
    #[arg(required_unless_present = "score")]
    pub lyric: Option<String>,
    /// Partitura: muestra la sílaba y los fonemas de cada nota.
    #[arg(long, conflicts_with = "lyric")]
    pub score: Option<PathBuf>,
    /// Dialecto (por defecto, el de la partitura o rioplatense).
    #[arg(long, value_enum)]
    pub dialect: Option<DialectArg>,
}
