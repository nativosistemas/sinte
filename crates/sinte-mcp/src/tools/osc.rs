//! Herramientas de Sinte Osc: `osc_save_preset` y `osc_render`.

use super::{
    Tool, merge, name_schema, notes_schema, overwrite_schema, params_schema, render_properties,
    single_track_project, tempo, tempo_schema, written,
};
use crate::args::{Args, flag, only, opt_object, opt_text, text};
use crate::error::ToolResult;
use crate::notes::{end_tick, parse_notes};
use crate::params;
use crate::render::{
    MAX_INSTRUMENT_RENDER_SECONDS, RENDER_KEYS, RenderOptions, frames_for_ticks, render_to_wav,
};
use crate::workspace::{FileKind, Workspace};
use serde_json::{Value, json};
use sinte_core::ParamId;
use sinte_preset::studio::Sound;
use sinte_preset::{Preset, validate_name};

/// Tempo por defecto de un render, en BPM.
pub const DEFAULT_TEMPO_BPM: f32 = 120.0;

/// `osc_save_preset`.
pub const SAVE_PRESET: Tool = Tool {
    name: "osc_save_preset",
    description: "Guarda un preset de Sinte Osc (sintetizador de un oscilador con filtro, LFO, \
        sub-oscilador, cuerda pulsada, chorus y efectos) en <carpeta>/<name>.json, en el formato \
        que abre Sinte Osc. Parte de `base` (un preset de la carpeta o de fábrica: Init, Pluck \
        Bass, Acid Line, Wobble, Warm Pad, Vibrato Lead, Tremolo Keys, Random Bleeps, Juno \
        Strings, Acoustic Guitar) y le aplica `params`. Usa list_parameters con program = \"osc\" \
        para ver las claves.",
    read_only: false,
    schema: save_schema,
    run: save_preset,
};

/// `osc_render`.
pub const RENDER: Tool = Tool {
    name: "osc_render",
    description: "Toca una secuencia de notas con un preset de Sinte Osc y la guarda como WAV \
        estéreo en <carpeta>/wav/. Las notas van en negras al `tempo` dado. Máximo 60 s.",
    read_only: false,
    schema: render_schema,
    run: render,
};

fn save_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": name_schema("Nombre del preset"),
            "base": { "type": "string", "description": "Preset de partida (de la carpeta o de fábrica). Sin él, los valores por defecto." },
            "params": params_schema("osc"),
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
                "preset": { "type": "string", "description": "Preset de Sinte Osc (de la carpeta o de fábrica)" },
                "notes": notes_schema("Notas a tocar"),
                "tempo": tempo_schema("120"),
            }),
            render_properties("el nombre del preset"),
        ]),
        "required": ["preset", "notes"],
        "additionalProperties": false
    })
}

fn save_preset(workspace: &Workspace, args: &Args) -> ToolResult<Value> {
    only(args, &["name", "base", "params", "overwrite"])?;
    let name = validate_name(text(args, "name")?)?;
    let mut preset = match opt_text(args, "base")? {
        Some(base) => workspace.osc_preset(base)?,
        None => Preset::defaults(""),
    };
    preset.name.clone_from(&name);
    let warnings = match opt_object(args, "params")? {
        Some(p) => params::apply(p, |_: ParamId| true, |id, v| preset.set(id, v))?,
        None => Vec::new(),
    };
    let text = sinte_preset::to_json(&preset);
    let path =
        workspace.write_text(FileKind::Osc, &name, &text, flag(args, "overwrite", false)?)?;
    Ok(written(&path, &warnings))
}

fn render(workspace: &Workspace, args: &Args) -> ToolResult<Value> {
    let mut keys = vec!["preset", "notes", "tempo"];
    keys.extend(RENDER_KEYS);
    only(args, &keys)?;
    let preset = workspace.osc_preset(text(args, "preset")?)?;
    let notes = parse_notes(args, 1)?;
    let tempo = tempo(args, DEFAULT_TEMPO_BPM)?;
    let options = RenderOptions::from_args(args, &preset.name)?;
    let frames = frames_for_ticks(end_tick(&notes), tempo, options.sample_rate);
    let project = single_track_project(Sound::Sinte(preset), tempo, notes, 1)?;
    render_to_wav(
        workspace,
        &project,
        frames,
        &options,
        MAX_INSTRUMENT_RENDER_SECONDS,
    )
}
