//! Contrato de línea de comandos de `sinte-sampler` (`specs/014-sinte-sampler/contracts/cli.md`).

use crate::cli::{LogFormat, LogLevel};
use clap::Parser;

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
}
