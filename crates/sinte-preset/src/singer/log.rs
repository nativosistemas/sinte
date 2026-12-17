//! Análisis de la letra con sus eventos de log (`specs/022-sinte-voz/contracts/logging-events.md`):
//! `lyric_analyzed` o `lyric_rejected`. Solo cuentas: la letra nunca sale en los logs.

use sinte_core::singer::{Lyric, LyricAnalysis, LyricError, analyze};
use web_time::Instant;

/// Quién analiza la letra (campo `origin` de los eventos).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyricOrigin {
    /// Panel de Sinte Voz o del estudio.
    Gui,
    /// Partitura (`sinte-voz render`, `voz_save_score`).
    Score,
    /// Proyecto del estudio.
    Project,
    /// Línea de comandos (`sinte-voz phonemes`, `--lyric`).
    Cli,
    /// Herramientas MCP.
    Mcp,
}

impl LyricOrigin {
    /// Nombre estable para los logs.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Gui => "gui",
            Self::Score => "score",
            Self::Project => "project",
            Self::Cli => "cli",
            Self::Mcp => "mcp",
        }
    }
}

/// Analiza una letra ya leída y registra el resultado.
///
/// # Errors
/// El [`LyricError`] del análisis.
pub fn analyze_logged(lyric: &Lyric, origin: LyricOrigin) -> Result<LyricAnalysis, LyricError> {
    let started = Instant::now();
    let result = analyze(lyric);
    log_result(lyric.as_str().chars().count(), &result, started, origin);
    result
}

/// Lee y analiza un texto, y registra el resultado.
///
/// # Errors
/// El [`LyricError`] de la lectura o del análisis.
pub fn parse_and_analyze_logged(
    text: &str,
    origin: LyricOrigin,
) -> Result<(Lyric, LyricAnalysis), LyricError> {
    let started = Instant::now();
    let result = Lyric::parse(text).and_then(|lyric| analyze(&lyric).map(|a| (lyric, a)));
    let analysis = result.as_ref().map(|(_, a)| a);
    match analysis {
        Ok(a) => log_ok(text.chars().count(), a, started, origin),
        Err(e) => log_err(e, origin),
    }
    result
}

fn log_result(
    chars: usize,
    result: &Result<LyricAnalysis, LyricError>,
    started: Instant,
    origin: LyricOrigin,
) {
    match result {
        Ok(a) => log_ok(chars, a, started, origin),
        Err(e) => log_err(e, origin),
    }
}

fn log_ok(chars: usize, analysis: &LyricAnalysis, started: Instant, origin: LyricOrigin) {
    tracing::debug!(
        event = "lyric_analyzed",
        chars,
        syllables = analysis.syllables.len(),
        warnings = analysis.warnings.len(),
        elapsed_us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX),
        origin = origin.key(),
    );
}

fn log_err(error: &LyricError, origin: LyricOrigin) {
    tracing::warn!(
        event = "lyric_rejected",
        reason = error.kind(),
        origin = origin.key()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins_have_stable_keys() {
        let keys = [
            LyricOrigin::Gui,
            LyricOrigin::Score,
            LyricOrigin::Project,
            LyricOrigin::Cli,
            LyricOrigin::Mcp,
        ]
        .map(LyricOrigin::key);
        assert_eq!(keys, ["gui", "score", "project", "cli", "mcp"]);
    }

    #[test]
    fn analysis_is_the_same_with_logging() {
        let (lyric, logged) = parse_and_analyze_logged("can-ta y no llo-res", LyricOrigin::Cli)
            .unwrap_or_else(|_| unreachable!());
        let plain = analyze(&lyric).unwrap_or_else(|_| unreachable!());
        assert_eq!(logged.syllables, plain.syllables);
        assert!(matches!(
            parse_and_analyze_logged("sol_es", LyricOrigin::Gui),
            Err(LyricError::BadJoin { .. })
        ));
    }
}
