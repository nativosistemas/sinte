//! `sinte-voz render` (spec 022, research R10): la partitura se convierte en un proyecto de una
//! pista VOZ y se renderiza con el mismo motor que el estudio.

use super::cli::{BankArgs, SingerRenderArgs};
use crate::render::{RenderError, RenderSummary};
use crate::studio::render::{StudioRenderRequest, render_to_wav};
use sinte_core::SampleRate;
use sinte_core::singer::SingerParamId;
use sinte_core::singer::{AliasScheme, Dialect, EngineChoice, LyricWarning, VoiceBank, assign};
use sinte_preset::PresetError;
use sinte_preset::singer::BankRef;
use sinte_preset::singer::bank::{BankReport, load_bank_shared};
use sinte_preset::singer::{
    LyricOrigin, Score, ScoreSound, SingerFormat, SingerPreset, analyze_logged, singer_factory,
    singer_library,
};
use std::path::Path;
use std::sync::Arc;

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
            .map(|d| with_bank_base(d.preset, path.parent()))
            .map_err(error);
    }
    if let Some(dir) = sinte_preset::default_dir() {
        let library = singer_library(&dir);
        if library.exists(reference) {
            let base = library.dir().map(Path::to_path_buf);
            return library
                .load(reference)
                .map(|d| with_bank_base(d.preset, base.as_deref()))
                .map_err(error);
        }
    }
    singer_factory(reference).ok_or_else(|| error(PresetError::NotFound))
}

/// Vuelve absoluta la carpeta del banco de un preset leído de `base` (spec 023).
fn with_bank_base(mut preset: SingerPreset, base: Option<&Path>) -> SingerPreset {
    if let Some(bank) = &mut preset.bank {
        bank.path = bank.resolve(base).to_string_lossy().into_owned();
    }
    preset
}

/// Aplica `--bank`, `--engine` y `--scheme` a un preset. `--bank` sin `--engine` canta con el
/// banco.
pub fn apply_bank_args(preset: &mut SingerPreset, args: &BankArgs) {
    if let Some(folder) = &args.bank {
        preset.bank = Some(BankRef {
            path: folder.to_string_lossy().into_owned(),
            scheme: None,
        });
        if args.engine.is_none() {
            preset.set(SingerParamId::Engine, 1.0);
        }
    }
    if let (Some(scheme), Some(bank)) = (args.scheme, &mut preset.bank) {
        bank.scheme = Some(AliasScheme::from(scheme));
    }
    if let Some(engine) = args.engine {
        let bank = EngineChoice::from(engine) == EngineChoice::Bank;
        preset.set(SingerParamId::Engine, if bank { 1.0 } else { 0.0 });
    }
}

/// Carga el banco del preset (si tiene) para validarlo antes de cantar. Devuelve el banco (para
/// que el render lo reutilice) y su informe.
///
/// # Errors
/// [`RenderError::Bank`].
pub fn load_preset_bank(
    preset: &SingerPreset,
) -> Result<Option<(Arc<VoiceBank>, BankReport)>, RenderError> {
    let Some(bank) = &preset.bank else {
        return Ok(None);
    };
    let loaded =
        load_bank_shared(&bank.resolve(None), bank.scheme, "cli").map_err(RenderError::Bank)?;
    Ok(Some((loaded.bank, loaded.report)))
}

/// Avisos de un banco para la salida de la CLI (uno por línea, sin el prefijo).
pub fn bank_warnings(report: &BankReport) -> Vec<String> {
    let mut out: Vec<String> = report.warnings.iter().map(ToString::to_string).collect();
    if report.more_warnings > 0 {
        out.push(format!("y {} avisos más del banco", report.more_warnings));
    }
    out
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

/// Avisos del banco que muestra `render` (el resto, `banco info`).
const MAX_RENDER_BANK_WARNINGS: usize = 3;

/// Banco y motor de la partitura (rutas relativas a ella) y de la línea de comandos sobre el
/// preset; carga el banco y suma sus primeros avisos.
fn apply_score_bank(
    score: &mut Score,
    preset: &mut SingerPreset,
    args: &SingerRenderArgs,
    warnings: &mut Vec<String>,
) -> Result<Option<Arc<VoiceBank>>, RenderError> {
    // El banco y el motor de la partitura (rutas relativas a ella) reemplazan los del preset.
    if let Some(mut bank) = score.bank.take() {
        bank.path = bank
            .resolve(args.score.parent())
            .to_string_lossy()
            .into_owned();
        preset.bank = Some(bank);
    }
    if let Some(engine) = score.engine.take() {
        let bank = engine == EngineChoice::Bank;
        preset.set(SingerParamId::Engine, if bank { 1.0 } else { 0.0 });
    }
    apply_bank_args(preset, &args.bank);
    let bank = load_preset_bank(preset)?.map(|(bank, report)| {
        // Del banco, solo los primeros avisos: el informe completo es `banco info`.
        let all = bank_warnings(&report);
        if all.len() > MAX_RENDER_BANK_WARNINGS {
            let more = all.len() - MAX_RENDER_BANK_WARNINGS;
            warnings.extend(all.into_iter().take(MAX_RENDER_BANK_WARNINGS));
            warnings.push(format!(
                "y {more} avisos más del banco (sinte-voz banco info los muestra)"
            ));
        } else {
            warnings.extend(all);
        }
        tracing::info!(
        event = "render_bank",
        bank = %report.name,
        scheme = report.scheme.map_or("", AliasScheme::key),
        fragments = report.fragments,
        );
        bank
    });
    Ok(bank)
}

/// Render validado.
#[derive(Debug, Clone)]
pub struct SingerRenderRequest {
    /// Exportación del proyecto de una pista.
    pub studio: StudioRenderRequest,
    /// Avisos de la partitura y de la letra (uno por línea en la salida).
    pub warnings: Vec<String>,
    /// Banco ya cargado: se retiene hasta el render para que no se lea dos veces.
    pub bank: Option<Arc<VoiceBank>>,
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
        let mut preset = match (&args.preset, &score.sound) {
            (Some(reference), _) => resolve_preset(reference)?,
            (None, ScoreSound::Preset(name)) => resolve_preset(name)?,
            (None, ScoreSound::Params(preset)) => preset.clone(),
        };
        let bank = apply_score_bank(&mut score, &mut preset, args, &mut warnings)?;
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
        Ok(Self {
            studio,
            warnings,
            bank,
        })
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
