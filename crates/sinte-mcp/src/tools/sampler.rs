//! Herramientas de Sinte Sampler: `sampler_save_preset` y `sampler_render`.

use super::{
    Tool, merge, name_schema, notes_schema, overwrite_schema, params_schema, render_properties,
    single_track_project, tempo, tempo_schema, written,
};
use crate::args::{Args, as_object, flag, only, opt_object, opt_text, text};
use crate::error::{ToolError, ToolResult};
use crate::notes::{end_tick, parse_notes};
use crate::params;
use crate::render::{
    MAX_INSTRUMENT_RENDER_SECONDS, RENDER_KEYS, RenderOptions, frames_for_ticks, render_to_wav,
};
use crate::tools::osc::DEFAULT_TEMPO_BPM;
use crate::workspace::{FileKind, Workspace};
use serde_json::{Value, json};
use sinte_core::sampler::SamplerParamId;
use sinte_preset::sampler::loader::{LoadOrigin, SampleLoader, SampleRef};
use sinte_preset::sampler::{FactorySample, SamplerPreset, sampler_to_json};
use sinte_preset::studio::Sound;
use sinte_preset::validate_name;

/// `sampler_save_preset`.
pub const SAVE_PRESET: Tool = Tool {
    name: "sampler_save_preset",
    description: "Guarda un preset de Sinte Sampler (toca un WAV repartido por el teclado, con nota \
        raíz, afinación, envolvente, filtro y bucle) en <carpeta>/sampler/<name>.json, en el \
        formato que abre Sinte Sampler. Parte de `base` (de la carpeta o de fábrica: Init, Pluck, \
        Warm Pad, Sub Bass), aplica `params` (ver list_parameters con program = \"sampler\") y, si \
        se da, cambia el sample: uno de fábrica (sine, pluck, pad, bass) o un .wav de la carpeta \
        de trabajo dado con su ruta relativa (por ejemplo \"samples/voz.wav\"). El preset guarda \
        la ruta del WAV, no su audio.",
    read_only: false,
    schema: save_schema,
    run: save_preset,
};

/// `sampler_render`.
pub const RENDER: Tool = Tool {
    name: "sampler_render",
    description: "Toca una secuencia de notas con un preset de Sinte Sampler y la guarda como WAV \
        estéreo en <carpeta>/wav/. Las notas van en negras al `tempo` dado. Máximo 60 s.",
    read_only: false,
    schema: render_schema,
    run: render,
};

fn sample_schema() -> Value {
    json!({
        "type": "object",
        "description": "Sample: {\"factory\": \"sine|pluck|pad|bass\"} o {\"file\": \"samples/mi.wav\"}",
        "properties": {
            "factory": { "type": "string", "enum": FactorySample::ALL.map(FactorySample::id) },
            "file": { "type": "string", "description": "Ruta relativa a la carpeta de trabajo de un .wav" }
        },
        "minProperties": 1,
        "maxProperties": 1,
        "additionalProperties": false
    })
}

fn save_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": name_schema("Nombre del preset"),
            "base": { "type": "string", "description": "Preset de partida (de la carpeta o de fábrica). Sin él, los valores por defecto y sin sample." },
            "params": params_schema("sampler"),
            "sample": sample_schema(),
            "overwrite": overwrite_schema()
        },
        "required": ["name"],
        "additionalProperties": false
    })
}

fn render_schema() -> Value {
    json!({
        "type": "object",
        "properties": merge(&[
            json!({
                "preset": { "type": "string", "description": "Preset de Sinte Sampler (de la carpeta o de fábrica)" },
                "notes": notes_schema("Notas a tocar"),
                "tempo": tempo_schema("120"),
            }),
            render_properties("el nombre del preset"),
        ]),
        "required": ["preset", "notes"],
        "additionalProperties": false
    })
}

/// Lee `{factory}` o `{file}`.
fn parse_sample(workspace: &Workspace, value: &Value) -> ToolResult<SampleRef> {
    let sample = as_object(value, "«sample»")?;
    only(sample, &["factory", "file"])?;
    match (opt_text(sample, "factory")?, opt_text(sample, "file")?) {
        (Some(id), None) => FactorySample::from_id(id)
            .map(SampleRef::Factory)
            .ok_or_else(|| ToolError::new(format!("no hay sample de fábrica «{id}»"))),
        (None, Some(file)) => workspace.sample_path(file).map(SampleRef::Path),
        _ => Err(ToolError::new(
            "«sample» lleva exactamente una clave: «factory» o «file»",
        )),
    }
}

/// Comprueba que el sample del preset se puede cargar.
fn check_sample(preset: &SamplerPreset) -> ToolResult<()> {
    if preset.sample == SampleRef::None {
        return Err(ToolError::new(format!(
            "el preset «{}» no tiene sample: guardalo con «sample» antes de renderizar",
            preset.name
        )));
    }
    SampleLoader::detached()
        .load_now(&preset.sample, LoadOrigin::Preset)
        .map(|_| ())
        .map_err(|e| ToolError::new(format!("no se pudo cargar el sample: {e}")))
}

fn save_preset(workspace: &Workspace, args: &Args) -> ToolResult<Value> {
    only(args, &["name", "base", "params", "sample", "overwrite"])?;
    let name = validate_name(text(args, "name")?)?;
    let mut preset = match opt_text(args, "base")? {
        Some(base) => workspace.sampler_preset(base)?,
        None => SamplerPreset::defaults(""),
    };
    preset.name.clone_from(&name);
    let warnings = match opt_object(args, "params")? {
        Some(p) => params::apply(p, |_: SamplerParamId| true, |id, v| preset.set(id, v))?,
        None => Vec::new(),
    };
    if let Some(sample) = args.get("sample") {
        preset.sample = parse_sample(workspace, sample)?;
        check_sample(&preset)?;
    }
    let path = workspace.write_text(
        FileKind::Sampler,
        &name,
        &sampler_to_json(&preset),
        flag(args, "overwrite", false)?,
    )?;
    Ok(written(&path, &warnings))
}

fn render(workspace: &Workspace, args: &Args) -> ToolResult<Value> {
    let mut keys = vec!["preset", "notes", "tempo"];
    keys.extend(RENDER_KEYS);
    only(args, &keys)?;
    let preset = workspace.sampler_preset(text(args, "preset")?)?;
    check_sample(&preset)?;
    let notes = parse_notes(args, 1)?;
    let tempo = tempo(args, DEFAULT_TEMPO_BPM)?;
    let options = RenderOptions::from_args(args, &preset.name)?;
    let frames = frames_for_ticks(end_tick(&notes), tempo, options.sample_rate);
    let project = single_track_project(Sound::Sampler(preset), tempo, notes, 1)?;
    render_to_wav(
        workspace,
        &project,
        frames,
        &options,
        MAX_INSTRUMENT_RENDER_SECONDS,
    )
}
