//! Binario `sinte-osc`: punto de entrada y mapeo de errores a códigos de salida
//! (0 = éxito, 1 = error de ejecución, 2 = uso inválido; ver `contracts/cli.md`).
#![forbid(unsafe_code)]

use clap::Parser;
use sinte_app::cli::{Cli, Command, PlayArgs};
use sinte_app::render::{RenderError, RenderRequest, render_to_wav};
use sinte_app::{logging, run};
use std::io::Write;
use std::process::ExitCode;

const EXIT_RUNTIME: u8 = 1;
const EXIT_USAGE: u8 = 2;

fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Err(error) = logging::init(cli.log_format, cli.log_level) {
        eprintln!("error: {error:#}");
        return ExitCode::from(EXIT_RUNTIME);
    }
    logging::install_panic_hook();
    let command = cli
        .command
        .unwrap_or_else(|| Command::Play(PlayArgs::default()));
    tracing::info!(
        event = "app_started",
        version = env!("CARGO_PKG_VERSION"),
        command = command.name()
    );
    let result = execute(command);
    match result {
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

fn execute(command: Command) -> anyhow::Result<()> {
    match command {
        Command::Play(args) => run::play(&args),
        Command::Render(args) => {
            let request = RenderRequest::from_args(&args)?;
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
        Command::Devices => list_devices(),
        Command::Presets => list_presets(),
    }
}

fn list_devices() -> anyhow::Result<()> {
    let mut out = std::io::stdout().lock();
    write_list(
        &mut out,
        "Salidas de audio",
        sinte_audio::list_output_devices(),
    )?;
    write_list(&mut out, "Entradas MIDI", sinte_audio::list_midi_ports())?;
    Ok(())
}

fn list_presets() -> anyhow::Result<()> {
    let mut out = std::io::stdout().lock();
    let factory: Vec<String> = sinte_preset::factory_names().map(str::to_owned).collect();
    write_list(&mut out, "Presets de fábrica", Ok::<_, String>(factory))?;
    match sinte_preset::default_dir() {
        Some(dir) => {
            let library = sinte_preset::PresetLibrary::new(&dir);
            write_list(
                &mut out,
                &format!("Presets de usuario ({})", dir.display()),
                library.list(),
            )?;
        }
        None => writeln!(
            out,
            "Presets de usuario: (sin directorio; define SINTE_PRESET_DIR)"
        )?,
    }
    Ok(())
}

fn write_list<E: std::fmt::Display>(
    out: &mut impl Write,
    title: &str,
    items: Result<Vec<String>, E>,
) -> std::io::Result<()> {
    writeln!(out, "{title}:")?;
    match items {
        Ok(items) if items.is_empty() => writeln!(out, "  (ninguno)"),
        Ok(items) => items
            .iter()
            .try_for_each(|item| writeln!(out, "  - {item}")),
        Err(error) => writeln!(out, "  (no disponible: {error})"),
    }
}
