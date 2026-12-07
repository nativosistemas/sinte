//! Binario `sinte-studio` (spec 010): estudio en vivo, exportación offline y dispositivos. Mismos
//! códigos de salida que `sinte` (0 = éxito, 1 = error de ejecución, 2 = uso inválido).
#![forbid(unsafe_code)]

use clap::Parser;
use sinte_app::logging;
use sinte_app::render::RenderError;
use sinte_app::studio::cli::{StudioCli, StudioCommand, StudioPlayArgs};
use sinte_app::studio::render::{StudioRenderRequest, render_to_wav};
use std::io::Write;
use std::process::ExitCode;

const EXIT_RUNTIME: u8 = 1;
const EXIT_USAGE: u8 = 2;

fn main() -> ExitCode {
    let cli = StudioCli::parse();
    if let Err(error) = logging::init(cli.log_format, cli.log_level) {
        eprintln!("error: {error:#}");
        return ExitCode::from(EXIT_RUNTIME);
    }
    logging::install_panic_hook();
    let command = cli
        .command
        .unwrap_or_else(|| StudioCommand::Play(StudioPlayArgs::default()));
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

fn execute(command: StudioCommand) -> anyhow::Result<()> {
    if let StudioCommand::Play(args) = &command {
        return sinte_app::studio::run::play(args);
    }
    let mut out = std::io::stdout().lock();
    match command {
        StudioCommand::Play(_) => {}
        StudioCommand::Render(args) => {
            let request = StudioRenderRequest::from_args(&args)?;
            let summary = render_to_wav(&request)?;
            writeln!(
                out,
                "{}: {} frames, {} Hz, 2 canales, f32 ({} ms)",
                request.output.display(),
                summary.frames,
                request.sample_rate.hz(),
                summary.elapsed_ms
            )?;
        }
        StudioCommand::Devices => {
            writeln!(out, "Salidas de audio:")?;
            for name in sinte_audio::list_output_devices().unwrap_or_default() {
                writeln!(out, "  {name}")?;
            }
            writeln!(out, "Entradas MIDI:")?;
            for name in sinte_audio::list_midi_ports().unwrap_or_default() {
                writeln!(out, "  {name}")?;
            }
        }
    }
    Ok(())
}
