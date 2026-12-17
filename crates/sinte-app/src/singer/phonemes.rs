//! `sinte-voz phonemes` (contracts/cli.md): cómo se silabea y se pronuncia una letra, palabra
//! por palabra, o nota por nota con `--score`.

use super::cli::PhonemesArgs;
use super::render::read_score;
use crate::render::RenderError;
use sinte_core::singer::{Dialect, Lyric, SungSyllable, Syllable, assign};
use sinte_preset::singer::{LyricOrigin, analyze_logged};
use std::fmt::Write as _;

/// Texto de la salida de `phonemes`.
///
/// # Errors
/// [`RenderError::Score`] si la letra o la partitura no son válidas.
pub fn phonemes(args: &PhonemesArgs) -> Result<String, RenderError> {
    if let Some(path) = &args.score {
        let (score, _) = read_score(path)?;
        let dialect = args
            .dialect
            .map(Dialect::from)
            .or(score.dialect)
            .unwrap_or_default();
        return Ok(by_note(&score.lyric, &score.notes, dialect));
    }
    let text = args.lyric.as_deref().unwrap_or_default();
    let lyric = Lyric::parse(text).map_err(|e| {
        tracing::warn!(
            event = "lyric_rejected",
            reason = e.kind(),
            origin = LyricOrigin::Cli.key()
        );
        score_error(e)
    })?;
    let dialect = args.dialect.map(Dialect::from).unwrap_or_default();
    by_word(&lyric, dialect)
}

fn score_error(e: sinte_core::singer::LyricError) -> RenderError {
    RenderError::Score(sinte_preset::singer::ScoreError::Lyric(e))
}

fn by_word(lyric: &Lyric, dialect: Dialect) -> Result<String, RenderError> {
    let analysis = analyze_logged(lyric, LyricOrigin::Cli).map_err(score_error)?;
    let width = analysis
        .words
        .iter()
        .map(|w| w.text.chars().count())
        .max()
        .unwrap_or(0)
        + 2;
    let mut out = String::new();
    for word in &analysis.words {
        let syllables: Vec<&str> = word.syllables.iter().map(Syllable::text).collect();
        let phones: Vec<String> = word.syllables.iter().map(|s| s.ipa(dialect)).collect();
        let joined = syllables.join("·");
        let _ = writeln!(
            out,
            "{:<width$}{:<width$}{}",
            word.text,
            joined,
            phones.join(" · "),
        );
    }
    for warning in &analysis.warnings {
        let _ = writeln!(out, "aviso: {warning}");
    }
    Ok(out)
}

fn by_note(lyric: &Lyric, notes: &[sinte_core::studio::ClipNote], dialect: Dialect) -> String {
    let mut out = String::new();
    let Ok(analysis) = analyze_logged(lyric, LyricOrigin::Score) else {
        return out;
    };
    let starts: Vec<(u64, u8)> = notes.iter().map(|n| (n.offset, n.note.value())).collect();
    let assignment = assign(&analysis, &starts);
    for (i, (note, syllable)) in notes.iter().zip(&assignment.syllables).enumerate() {
        let (text, phones) = match syllable {
            Some(SungSyllable::Syllable(s)) => (s.text().to_owned(), s.ipa(dialect)),
            Some(SungSyllable::Melisma) => ("~".to_owned(), "~".to_owned()),
            None => ("—".to_owned(), "—".to_owned()),
        };
        let _ = writeln!(
            out,
            "{:>4}  {:<5}{:<10}{}",
            i + 1,
            note.note.name(),
            text,
            phones
        );
    }
    for warning in &analysis.warnings {
        let _ = writeln!(out, "aviso: {warning}");
    }
    if assignment.unsung > 0 {
        let _ = writeln!(
            out,
            "aviso: {} sílabas quedaron sin nota.",
            assignment.unsung
        );
    }
    out
}
