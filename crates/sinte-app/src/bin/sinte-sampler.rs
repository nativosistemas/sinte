//! Binario `sinte-sampler`: sampler (spec 014). Mismos códigos de salida que `sinte`
//! (0 = éxito, 1 = error de ejecución, 2 = uso inválido; ver `contracts/cli.md`).
#![forbid(unsafe_code)]

use clap::{CommandFactory, Parser};
use sinte_app::sampler::cli::SamplerCli;
use std::process::ExitCode;

const EXIT_RUNTIME: u8 = 1;

fn main() -> ExitCode {
    let _cli = SamplerCli::parse();
    // Esqueleto (T003): de momento solo muestra la ayuda.
    match SamplerCli::command().print_help() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(EXIT_RUNTIME)
        }
    }
}
