//! Herramientas de consulta: `list_files` y `list_parameters`.

use super::Tool;
use super::drums::TRACK_KEYS;
use crate::args::{Args, only, text};
use crate::error::{ToolError, ToolResult};
use crate::params::table;
use crate::workspace::{FileKind, SAMPLES_SUBDIR, Workspace};
use serde_json::{Value, json};
use sinte_core::ParamId;
use sinte_core::drums::DrumParamId;
use sinte_core::sampler::SamplerParamId;
use sinte_core::singer::SingerParamId;
use sinte_preset::drums::drum_factory_names;
use sinte_preset::sampler::sampler_factory_names;
use sinte_preset::singer::singer_factory_names;

/// `list_files`.
pub const LIST_FILES: Tool = Tool {
    name: "list_files",
    description: "Lista lo que hay en la carpeta de trabajo de Sinte: presets de Sinte Osc, kits de \
        Sinte Drums, presets de Sinte Sampler y de Sinte Voz (los del usuario y los de fábrica), \
        partituras de Sinte Voz, proyectos de Sinte \
        Studio, los .wav de samples/ que se pueden usar en el sampler y los WAV ya renderizados.",
    read_only: true,
    schema: empty_schema,
    run: list_files,
};

/// `list_parameters`.
pub const LIST_PARAMETERS: Tool = Tool {
    name: "list_parameters",
    description: "Lista los parámetros de Sinte Osc, Sinte Drums o Sinte Sampler: clave, rango, \
        valor por defecto, unidad y opciones. Las claves son las que aceptan las herramientas que \
        guardan presets en `params`.",
    read_only: true,
    schema: parameters_schema,
    run: list_parameters,
};

fn empty_schema() -> Value {
    json!({ "type": "object", "properties": {}, "additionalProperties": false })
}

fn parameters_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "program": { "type": "string", "enum": ["osc", "drums", "sampler", "voz"] }
        },
        "required": ["program"],
        "additionalProperties": false
    })
}

fn list_files(workspace: &Workspace, args: &Args) -> ToolResult<Value> {
    only(args, &[])?;
    let user = |kind: FileKind| workspace.list_dir(kind.subdir(), kind.extension());
    let samples: Vec<String> = workspace
        .list_dir(SAMPLES_SUBDIR, "wav")
        .into_iter()
        .map(|stem| format!("{SAMPLES_SUBDIR}/{stem}.wav"))
        .collect();
    Ok(json!({
        "dir": workspace.root().display().to_string(),
        "osc": { "user": user(FileKind::Osc), "factory": sinte_preset::factory_names().collect::<Vec<_>>() },
        "drums": { "user": user(FileKind::Drums), "factory": drum_factory_names().collect::<Vec<_>>() },
        "sampler": { "user": user(FileKind::Sampler), "factory": sampler_factory_names().collect::<Vec<_>>() },
        "voz": { "user": user(FileKind::Voz), "factory": singer_factory_names().collect::<Vec<_>>(), "scores": user(FileKind::Score) },
        "studio": { "user": user(FileKind::Studio) },
        "samples": samples,
        "wav": user(FileKind::Wav),
    }))
}

fn list_parameters(_workspace: &Workspace, args: &Args) -> ToolResult<Value> {
    only(args, &["program"])?;
    let program = text(args, "program")?;
    match program {
        "osc" => Ok(json!({ "program": program, "params": table(|_: ParamId| true) })),
        "drums" => Ok(json!({
            "program": program,
            "params": table(DrumParamId::in_preset),
            "tracks": TRACK_KEYS,
        })),
        "sampler" => Ok(json!({ "program": program, "params": table(|_: SamplerParamId| true) })),
        "voz" => Ok(json!({ "program": program, "params": table(|_: SingerParamId| true) })),
        _ => Err(ToolError::new(
            "«program» debe ser osc, drums, sampler o voz",
        )),
    }
}
