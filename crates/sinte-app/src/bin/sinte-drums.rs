//! Binario `sinte-drums`: caja de ritmos sintetizada (spec 009). Mismos códigos de salida que
//! `sinte` (0 = éxito, 1 = error de ejecución, 2 = uso inválido; ver `contracts/cli.md`).
#![forbid(unsafe_code)]

use clap::Parser;
use sinte_app::cli::PlayArgs;
use sinte_app::drums::cli::{DrumsCli, DrumsCommand};
use sinte_app::drums::render::{DrumRenderRequest, render_to_wav};
use sinte_app::logging;
use sinte_app::render::RenderError;
use sinte_preset::drums::{drum_factory_names, drum_library};
use std::io::Write;
use std::process::ExitCode;

const EXIT_RUNTIME: u8 = 1;
const EXIT_USAGE: u8 = 2;

fn main() -> ExitCode {
    let cli = DrumsCli::parse();
    if let Err(error) = logging::init(cli.log_format, cli.log_level) {
        eprintln!("error: {error:#}");
        return ExitCode::from(EXIT_RUNTIME);
    }
    logging::install_panic_hook();
    let command = cli
        .command
        .unwrap_or_else(|| DrumsCommand::Play(PlayArgs::default()));
    tracing::info!(
        event = "app_started",
        version = env!("CARGO_PKG_VERSION"),
        command = command.name()
    );
    match execute(command) {
        Ok(()) => {
            tracing::info!(event = "app_stopped");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error:#}");
            let usage = error
                .downcast_ref::<RenderError>()
                .is_some_and(RenderError::is_usage);
            ExitCode::from(if usage { EXIT_USAGE } else { EXIT_RUNTIME })
        }
    }
}

fn execute(command: DrumsCommand) -> anyhow::Result<()> {
    match command {
        DrumsCommand::Play(args) => sinte_app::drums::run::play(&args),
        DrumsCommand::Render(args) => {
            let request = DrumRenderRequest::from_args(&args)?;
            let summary = render_to_wav(&request)?;
            let mut out = std::io::stdout().lock();
            writeln!(
                out,
                "{}: {} frames, {} Hz, 2 canales, f32 ({} ms)",
                request.output.display(),
                summary.frames,
                request.sample_rate.hz(),
                summary.elapsed_ms
            )?;
            Ok(())
        }
        DrumsCommand::Presets => list_kits(),
        DrumsCommand::Devices => list_devices(),
    }
}

fn list_kits() -> anyhow::Result<()> {
    let mut out = std::io::stdout().lock();
    for name in drum_factory_names() {
        writeln!(out, "fábrica  {name}")?;
    }
    if let Some(dir) = sinte_preset::default_dir() {
        let user = drum_library(&dir).list().unwrap_or_default();
        for name in user {
            writeln!(out, "usuario  {name}")?;
        }
    }
    Ok(())
}

fn list_devices() -> anyhow::Result<()> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "Salidas de audio:")?;
    for name in sinte_audio::list_output_devices().unwrap_or_default() {
        writeln!(out, "  {name}")?;
    }
    writeln!(out, "Entradas MIDI:")?;
    for name in sinte_audio::list_midi_ports().unwrap_or_default() {
        writeln!(out, "  {name}")?;
    }
    Ok(())
}
