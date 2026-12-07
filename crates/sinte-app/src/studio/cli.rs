//! Contrato de línea de comandos de `sinte-studio` (`specs/010-sinte-studio/contracts/cli.md`).
//! Mismas opciones globales y de `play` que `sinte`.

use crate::cli::{LogFormat, LogLevel, PlayArgs};
use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

/// Estudio para tocar en vivo y grabar.
#[derive(Debug, Parser)]
#[command(
    name = "sinte-studio",
    version,
    about = "Sinte Studio: estudio para tocar en vivo y grabar con Sinte y Sinte Drums"
)]
pub struct StudioCli {
    /// Formato de los logs en stderr.
    #[arg(long, value_enum, default_value_t = LogFormat::Pretty, global = true)]
    pub log_format: LogFormat,
    /// Nivel de log si `RUST_LOG` no está definido.
    #[arg(long, value_enum, default_value_t = LogLevel::Info, global = true)]
    pub log_level: LogLevel,
    /// Comando (por defecto `play`).
    #[command(subcommand)]
    pub command: Option<StudioCommand>,
}

/// Subcomandos.
#[derive(Debug, Subcommand)]
pub enum StudioCommand {
    /// Abre el estudio con audio en tiempo real.
    Play(StudioPlayArgs),
    /// Exporta un proyecto a un WAV estéreo f32 (sin audio ni pantalla).
    Render(StudioRenderArgs),
    /// Lista dispositivos de salida de audio y puertos MIDI de entrada.
    Devices,
}

impl StudioCommand {
    /// Nombre estable del comando para logs.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Play(_) => "play",
            Self::Render(_) => "render",
            Self::Devices => "devices",
        }
    }
}

/// Argumentos de `play`.
#[derive(Debug, Clone, Default, Args)]
pub struct StudioPlayArgs {
    /// Opciones comunes del modo en vivo.
    #[command(flatten)]
    pub play: PlayArgs,
    /// Proyecto que se abre al arrancar (`.json`).
    #[arg(long)]
    pub project: Option<PathBuf>,
}

/// Argumentos de `render`.
#[derive(Debug, Clone, Args)]
pub struct StudioRenderArgs {
    /// Proyecto de Sinte Studio (`.json`).
    pub project: PathBuf,
    /// Archivo WAV de salida.
    pub output: PathBuf,
    /// Segundos de cola tras el final del último clip.
    #[arg(long, default_value_t = super::render::DEFAULT_TAIL_SECONDS, value_parser = tail)]
    pub tail: f32,
    /// Frecuencia de muestreo en Hz (44100, 48000, 88200 o 96000).
    #[arg(long, default_value_t = 48_000)]
    pub sample_rate: u32,
    /// Sobrescribir el archivo de salida si existe.
    #[arg(long)]
    pub force: bool,
}

fn tail(text: &str) -> Result<f32, String> {
    let value: f32 = text
        .parse()
        .map_err(|_| format!("«{text}» no es un número"))?;
    let max = crate::render::MAX_TAIL_SECONDS;
    if value.is_finite() && (0.0..=max).contains(&value) {
        Ok(value)
    } else {
        Err(format!("fuera de rango [0, {max}]"))
    }
}
