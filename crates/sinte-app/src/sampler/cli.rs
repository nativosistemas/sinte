//! Contrato de línea de comandos de `sinte-sampler` (`specs/014-sinte-sampler/contracts/cli.md`).
//! Mismas opciones globales y de `play` que `sinte`.

use crate::cli::{LogFormat, LogLevel, PlayArgs};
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
    /// Lista dispositivos de salida de audio y puertos MIDI de entrada.
    Devices,
}

impl SamplerCommand {
    /// Nombre estable del comando para logs.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Play(_) => "play",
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
