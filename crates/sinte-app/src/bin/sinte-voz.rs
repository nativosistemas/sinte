//! Binario `sinte-voz`: voz cantada (spec 022). Mismos códigos de salida que `sinte`
//! (0 = éxito, 1 = error de ejecución, 2 = uso inválido; ver `contracts/cli.md`).
#![forbid(unsafe_code)]

use clap::Parser;
use sinte_app::logging;
use sinte_app::render::RenderError;
use sinte_app::singer::cli::{BancoCommand, SingerCli, SingerCommand, SingerPlayArgs};
use sinte_app::singer::phonemes::phonemes;
use sinte_app::singer::render::{SingerRenderRequest, render_score};
use sinte_preset::singer::{singer_factory_names, singer_library};
use std::io::Write;
use std::process::ExitCode;

const EXIT_RUNTIME: u8 = 1;
const EXIT_USAGE: u8 = 2;

fn main() -> ExitCode {
    let cli = SingerCli::parse();
    if let Err(error) = logging::init(cli.log_format, cli.log_level) {
        eprintln!("error: {error:#}");
        return ExitCode::from(EXIT_RUNTIME);
    }
    logging::install_panic_hook();
    let command = cli
        .command
        .unwrap_or_else(|| SingerCommand::Play(SingerPlayArgs::default()));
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

fn execute(command: SingerCommand) -> anyhow::Result<()> {
    let mut out = std::io::stdout().lock();
    match command {
        SingerCommand::Play(args) => sinte_app::singer::run::play(&args),
        SingerCommand::Render(args) => {
            let request = SingerRenderRequest::from_args(&args)?;
            for warning in &request.warnings {
                writeln!(out, "aviso: {warning}")?;
            }
            let summary = render_score(&request)?;
            writeln!(
                out,
                "{}: {} frames, {} Hz, 2 canales, f32 ({} ms)",
                args.output.display(),
                summary.frames,
                request.studio.sample_rate.hz(),
                summary.elapsed_ms
            )?;
            Ok(())
        }
        SingerCommand::Phonemes(args) => {
            write!(out, "{}", phonemes(&args)?)?;
            Ok(())
        }
        SingerCommand::Presets => {
            for name in singer_factory_names() {
                writeln!(out, "fábrica  {name}")?;
            }
            if let Some(dir) = sinte_preset::default_dir() {
                for name in singer_library(&dir).list().unwrap_or_default() {
                    writeln!(out, "usuario  {name}")?;
                }
            }
            Ok(())
        }
        SingerCommand::Banco(BancoCommand::Info(args)) => {
            write!(out, "{}", sinte_app::singer::bank::info(&args)?)?;
            Ok(())
        }
        SingerCommand::Devices => {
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
    }
}
