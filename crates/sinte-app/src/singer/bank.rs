//! `sinte-voz banco` (spec 023, contracts/cli.md): informe de un banco de voz.

use super::cli::BancoInfoArgs;
use super::render::bank_warnings;
use crate::render::RenderError;
use sinte_core::singer::AliasScheme;
use sinte_preset::singer::bank::{BankReport, load_bank};
use std::fmt::Write as _;

/// Texto del informe de un banco ya cargado.
pub fn report_text(report: &BankReport) -> String {
    let mut out = String::new();
    let scheme = report.scheme.map_or("—", AliasScheme::key);
    let units = &report.units;
    let _ = writeln!(out, "banco: {}", report.name);
    let _ = writeln!(out, "esquema: {scheme}");
    let _ = writeln!(out, "tonos: {}", report.pitches);
    let _ = writeln!(
        out,
        "fragmentos: {} usados, {} descartados ({:.1} MB de audio, {} ms)",
        report.fragments,
        report.skipped,
        u64_mb(report.bytes),
        report.elapsed_ms
    );
    let _ = writeln!(
        out,
        "ataques del español: {} exactos, {} con sustituto, {} sin fragmento",
        units.exact, units.substituted, units.missing
    );
    for (context, alias) in &units.substitutions {
        let _ = writeln!(out, "  sustituto: {context} → {alias}");
    }
    for context in &units.missing_list {
        let _ = writeln!(out, "  sin fragmento: {context}");
    }
    for warning in bank_warnings(report) {
        let _ = writeln!(out, "aviso: {warning}");
    }
    let attribution = report.attribution.trim();
    if !attribution.is_empty() {
        let _ = writeln!(out, "atribución:");
        for line in attribution.lines() {
            let _ = writeln!(out, "  {line}");
        }
    }
    out
}

fn u64_mb(bytes: u64) -> f64 {
    // Bytes de un banco (≤ 512 MiB): exacto en `f64`.
    #[allow(clippy::cast_precision_loss)]
    let mb = bytes as f64 / 1_048_576.0;
    mb
}

/// `banco info`.
///
/// # Errors
/// [`RenderError::Bank`] (carpeta inexistente: uso inválido; banco rechazado: ejecución).
pub fn info(args: &BancoInfoArgs) -> Result<String, RenderError> {
    let loaded = load_bank(&args.folder, args.scheme.map(AliasScheme::from), "cli")
        .map_err(RenderError::Bank)?;
    Ok(report_text(&loaded.report))
}
