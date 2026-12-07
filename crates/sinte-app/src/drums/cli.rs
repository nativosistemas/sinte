//! Contrato de línea de comandos de `sinte-drums` (`specs/009-sinte-drums/contracts/cli.md`).
//! Mismas opciones globales y de `play` que `sinte`; los rangos se validan aquí y otra vez en
//! el dominio (`DrumRenderRequest`).

use crate::cli::{LogFormat, LogLevel, PlayArgs};
use clap::{Args, Parser, Subcommand};
use sinte_core::constants::{MAX_SWING, MAX_TEMPO_BPM, MIN_SWING, MIN_TEMPO_BPM};
use std::path::PathBuf;

/// Caja de ritmos sintetizada.
#[derive(Debug, Parser)]
#[command(
    name = "sinte-drums",
    version,
    about = "Sinte Drums: caja de ritmos sintetizada escrita en Rust"
)]
pub struct DrumsCli {
    /// Formato de los logs en stderr.
    #[arg(long, value_enum, default_value_t = LogFormat::Pretty, global = true)]
    pub log_format: LogFormat,
    /// Nivel de log si `RUST_LOG` no está definido.
    #[arg(long, value_enum, default_value_t = LogLevel::Info, global = true)]
    pub log_level: LogLevel,
    /// Comando (por defecto `play`).
    #[command(subcommand)]
    pub command: Option<DrumsCommand>,
}

/// Subcomandos.
#[derive(Debug, Subcommand)]
pub enum DrumsCommand {
    /// Abre el panel y el audio en tiempo real.
    Play(PlayArgs),
    /// Renderiza compases de un patrón a un WAV estéreo f32 (sin audio ni pantalla).
    Render(DrumRenderArgs),
    /// Lista los kits de fábrica y de usuario.
    Presets,
    /// Lista dispositivos de salida de audio y puertos MIDI de entrada.
    Devices,
}

impl DrumsCommand {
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

/// Argumentos de `render`.
#[derive(Debug, Clone, Args)]
pub struct DrumRenderArgs {
    /// Archivo WAV de salida.
    pub output: PathBuf,
    /// Kit: nombre de fábrica, de usuario o ruta a un `.json` (por defecto, `Init`).
    #[arg(long)]
    pub preset: Option<String>,
    /// Patrón 1–16 (por defecto, el del kit).
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=16))]
    pub pattern: Option<u8>,
    /// Compases que suena el secuenciador.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    pub bars: u32,
    /// Tempo en BPM (por defecto, el del kit).
    #[arg(long, value_parser = tempo)]
    pub tempo: Option<f32>,
    /// Swing en % (50–75; por defecto, el del kit).
    #[arg(long, value_parser = swing_percent)]
    pub swing: Option<f32>,
    /// Segundos de cola tras el último compás.
    #[arg(long, default_value_t = 1.0, value_parser = tail)]
    pub tail: f32,
    /// Frecuencia de muestreo en Hz (44100, 48000, 88200 o 96000).
    #[arg(long, default_value_t = 48_000)]
    pub sample_rate: u32,
    /// Sobrescribir el archivo de salida si existe.
    #[arg(long)]
    pub force: bool,
}

fn float_in(text: &str, min: f32, max: f32) -> Result<f32, String> {
    let value: f32 = text
        .parse()
        .map_err(|_| format!("«{text}» no es un número"))?;
    if value.is_finite() && (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(format!("fuera de rango [{min}, {max}]"))
    }
}

fn tempo(text: &str) -> Result<f32, String> {
    float_in(text, MIN_TEMPO_BPM, MAX_TEMPO_BPM)
}

fn swing_percent(text: &str) -> Result<f32, String> {
    float_in(text, MIN_SWING * 100.0, MAX_SWING * 100.0).map(|p| p / 100.0)
}

fn tail(text: &str) -> Result<f32, String> {
    float_in(text, 0.0, crate::render::MAX_TAIL_SECONDS)
}
