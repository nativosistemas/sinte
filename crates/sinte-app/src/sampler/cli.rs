//! Contrato de línea de comandos de `sinte-sampler` (`specs/014-sinte-sampler/contracts/cli.md`).
//! Mismas opciones globales y de `play` que `sinte`.

use crate::cli::{LogFormat, LogLevel, PlayArgs, sample_rate, seconds, tail};
use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

/// Sampler: reproduce un sample WAV por todo el teclado.
#[derive(Debug, Parser)]
#[command(
    name = "sinte-sampler",
    version,
    about = "Sinte Sampler: sampler escrito en Rust"
)]
pub struct SamplerCli {
    /// Formato de los logs en stderr.
    #[arg(long, value_enum, default_value_t = LogFormat::Pretty, global = true)]
    pub log_format: LogFormat,
    /// Nivel de log si `RUST_LOG` no está definido.
    #[arg(long, value_enum, default_value_t = LogLevel::Info, global = true)]
    pub log_level: LogLevel,
    /// Comando (por defecto `play`).
    #[command(subcommand)]
    pub command: Option<SamplerCommand>,
}

/// Subcomandos.
#[derive(Debug, Subcommand)]
pub enum SamplerCommand {
    /// Abre el panel y el audio en tiempo real.
    Play(SamplerPlayArgs),
    /// Renderiza una nota a un WAV estéreo f32 (sin audio ni pantalla).
    Render(SamplerRenderArgs),
    /// Lista los presets de fábrica y de usuario.
    Presets,
    /// Lista dispositivos de salida de audio y puertos MIDI de entrada.
    Devices,
}

impl SamplerCommand {
    /// Nombre estable del comando para logs.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Play(_) => "play",
            Self::Render(_) => "render",
            Self::Presets => "presets",
            Self::Devices => "devices",
        }
    }
}

/// Argumentos de `play`.
#[derive(Debug, Clone, Default, Args)]
pub struct SamplerPlayArgs {
    /// Opciones comunes del modo en vivo.
    #[command(flatten)]
    pub play: PlayArgs,
    /// Sample WAV que se carga al arrancar.
    #[arg(long)]
    pub sample: Option<PathBuf>,
}

/// Argumentos de `render`.
#[derive(Debug, Clone, Args)]
pub struct SamplerRenderArgs {
    /// Archivo WAV de salida.
    pub output: PathBuf,
    /// Sample WAV que se toca (sustituye al del preset).
    #[arg(long)]
    pub sample: Option<PathBuf>,
    /// Preset: de fábrica, de usuario o ruta a un `.json` (por defecto «Init»).
    #[arg(long)]
    pub preset: Option<String>,
    /// Nota MIDI (C4 = 60).
    #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u8).range(0..=127))]
    pub note: u8,
    /// Velocidad (1–127).
    #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u8).range(1..=127))]
    pub velocity: u8,
    /// Segundos con la nota pulsada (0 < d ≤ 60).
    #[arg(long, default_value_t = 1.0, value_parser = seconds)]
    pub duration: f32,
    /// Segundos extra tras soltar la nota (0–30).
    #[arg(long, default_value_t = 2.0, value_parser = tail)]
    pub tail: f32,
    /// Frecuencia de muestreo (44100, 48000, 88200 o 96000).
    #[arg(long, default_value_t = 48_000, value_parser = sample_rate)]
    pub sample_rate: u32,
    /// Sobrescribe la salida si existe.
    #[arg(long)]
    pub force: bool,
}
