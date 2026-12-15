//! `sinte-mcp`: servidor MCP de Sinte sobre stdio (spec 020, `contracts/cli.md`).
//!
//! Raíz de composición: lee los argumentos, abre la carpeta de trabajo, configura los logs en la
//! salida de error y atiende la sesión hasta que se cierra la entrada.

use clap::{Parser, ValueEnum};
use sinte_mcp::{Server, Workspace, WorkspaceError};
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use tracing_subscriber::EnvFilter;

/// Formato de los logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum LogFormat {
    Pretty,
    Json,
}

/// Servidor MCP de Sinte: herramientas para Sinte Osc, Drums, Sampler y Studio sobre archivos.
#[derive(Debug, Parser)]
#[command(name = "sinte-mcp", version)]
struct Cli {
    /// Carpeta de trabajo (por defecto, el directorio de presets de Sinte). Debe existir.
    #[arg(long, value_name = "CARPETA")]
    dir: Option<PathBuf>,
    /// Formato de los logs en la salida de error.
    #[arg(long, value_enum, default_value_t = LogFormat::Pretty)]
    log_format: LogFormat,
}

fn init_logging(format: LogFormat) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(io::stderr)
        .with_ansi(false)
        .with_target(true);
    // Si ya hay un suscriptor (no debería), se sigue sin logs: no es motivo para fallar.
    let _ = match format {
        LogFormat::Pretty => builder.try_init(),
        LogFormat::Json => builder.json().with_current_span(false).try_init(),
    };
}

fn open_workspace(dir: Option<PathBuf>) -> Result<Workspace, WorkspaceError> {
    let dir = dir
        .or_else(sinte_preset::default_dir)
        .ok_or(WorkspaceError::NoDefault)?;
    Workspace::open(&dir)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    init_logging(cli.log_format);
    tracing::info!(
        event = "app_started",
        version = env!("CARGO_PKG_VERSION"),
        command = "mcp"
    );
    let workspace = match open_workspace(cli.dir) {
        Ok(workspace) => workspace,
        Err(e) => {
            tracing::error!(event = "app_failed", error = %e);
            return ExitCode::from(2);
        }
    };
    tracing::debug!(event = "mcp_ready", dir = %workspace.root().display());
    let server = Server::new(workspace);
    let stdin = io::stdin().lock();
    let stdout = io::stdout().lock();
    match server.serve(stdin, stdout) {
        Ok(_) => {
            tracing::info!(event = "mcp_stopped", reason = "eof");
            ExitCode::SUCCESS
        }
        Err(e) => {
            tracing::error!(event = "mcp_stopped", reason = "io_error", error = %e);
            ExitCode::from(1)
        }
    }
}
