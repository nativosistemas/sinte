//! `sinte-voz render` (spec 022, research R10): la partitura se convierte en un proyecto de una
//! pista VOZ y se renderiza con el mismo motor que el estudio.

use super::cli::SingerRenderArgs;
use crate::render::{RenderError, RenderSummary};
use crate::studio::render::{StudioRenderRequest, render_to_wav};
use sinte_core::SampleRate;
use sinte_core::singer::{Dialect, LyricWarning, assign};
use sinte_preset::PresetError;
use sinte_preset::singer::{
    LyricOrigin, Score, ScoreSound, SingerFormat, SingerPreset, analyze_logged, singer_factory,
    singer_library,
};
use std::path::Path;

/// Resuelve un preset: ruta `.json`, o nombre de usuario o de fábrica.
///
/// # Errors
/// [`RenderError::Preset`] si no existe o no se puede leer.
pub fn resolve_preset(reference: &str) -> Result<SingerPreset, RenderError> {
    let error = |e| RenderError::Preset(reference.to_owned(), e);
    let path = Path::new(reference);
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
    {
        return sinte_preset::load_path_as::<SingerFormat>(path)
            .map(|d| d.preset)
            .map_err(error);
    }
    if let Some(library) = sinte_preset::default_dir().map(|dir| singer_library(&dir))
        && library.exists(reference)
    {
        return library.load(reference).map(|d| d.preset).map_err(error);
    }
    singer_factory(reference).ok_or_else(|| error(PresetError::NotFound))
}

/// Lee una partitura (≤ 64 KiB).
///
/// # Errors
/// [`RenderError::Io`] si no se puede leer; [`RenderError::Score`] si no es válida.
pub fn read_score(path: &Path) -> Result<(Score, Vec<String>), RenderError> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| RenderError::Io(format!("no se pudo leer la partitura: {}", e.kind())))?;
    let decoded = Score::from_json(&text)?;
    Ok((decoded.score, decoded.warnings))
}

/// Render validado.
#[derive(Debug, Clone)]
pub struct SingerRenderRequest {
    /// Exportación del proyecto de una pista.
    pub studio: StudioRenderRequest,
    /// Avisos de la partitura y de la letra (uno por línea en la salida).
    pub warnings: Vec<String>,
}

impl SingerRenderRequest {
    /// Valida los argumentos.
    ///
    /// # Errors
    /// Partitura o preset inválidos, frecuencia, cola o salida.
    pub fn from_args(args: &SingerRenderArgs) -> Result<Self, RenderError> {
        let sample_rate = SampleRate::for_render(args.sample_rate)?;
        let (mut score, mut warnings) = read_score(&args.score)?;
        if let Some(dialect) = args.dialect {
            score.dialect = Some(Dialect::from(dialect));
        }
        let preset = match (&args.preset, &score.sound) {
            (Some(reference), _) => resolve_preset(reference)?,
            (None, ScoreSound::Preset(name)) => resolve_preset(name)?,
            (None, ScoreSound::Params(preset)) => preset.clone(),
        };
        let (lyric_warnings, syllables) = lyric_report(&score);
        warnings.extend(lyric_warnings);
        let project = score.to_project(&preset)?;
        let studio = StudioRenderRequest::new(
            project,
            sample_rate,
            args.tail,
            args.output.clone(),
            args.force,
        )?;
        tracing::info!(
            event = "render_started",
            score = %score.name,
            preset = %preset.name,
            notes = score.notes.len(),
            syllables,
            sample_rate = sample_rate.hz(),
            output = %args.output.display(),
        );
        Ok(Self { studio, warnings })
    }
}

/// Avisos de la letra (caracteres ignorados y sílabas sin nota) y número de sílabas.
pub fn lyric_report(score: &Score) -> (Vec<String>, usize) {
    let Ok(analysis) = analyze_logged(&score.lyric, LyricOrigin::Score) else {
        return (Vec::new(), 0);
    };
    let starts: Vec<(u64, u8)> = score
        .notes
        .iter()
        .map(|n| (n.offset, n.note.value()))
        .collect();
    let unsung = assign(&analysis, &starts).unsung;
    let mut warnings: Vec<String> = analysis.warnings.iter().map(ToString::to_string).collect();
    if unsung > 0 {
        tracing::info!(event = "lyric_unsung", count = unsung, origin = "score");
        warnings.push(LyricWarning::UnsungSyllables { count: unsung }.to_string());
    }
    (warnings, analysis.syllables.len())
}

/// Renderiza a WAV.
///
/// # Errors
/// [`RenderError::Io`] o [`RenderError::Exists`].
pub fn render_score(request: &SingerRenderRequest) -> Result<RenderSummary, RenderError> {
    let summary = render_to_wav(&request.studio)?;
    tracing::info!(
        event = "render_finished",
        frames = summary.frames,
        elapsed_ms = summary.elapsed_ms,
        output = %request.studio.output.display(),
    );
    Ok(summary)
}
