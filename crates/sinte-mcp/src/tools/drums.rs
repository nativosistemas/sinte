//! Herramientas de Sinte Drums: `drums_save_kit` y `drums_render`.

use super::{
    Tool, merge, name_schema, overwrite_schema, params_schema, render_properties,
    single_track_project, tempo, tempo_schema, written,
};
use crate::args::{
    Args, as_object, flag, integer, only, opt_array, opt_integer, opt_object, opt_text, text,
};
use crate::error::{ToolError, ToolResult};
use crate::params;
use crate::render::{
    MAX_INSTRUMENT_RENDER_SECONDS, RENDER_KEYS, RenderOptions, frames_for_ticks, render_to_wav,
};
use crate::workspace::{FileKind, Workspace};
use serde_json::{Value, json};
use sinte_core::constants::{DRUM_PATTERNS, DRUM_TRACKS, TICKS_PER_BAR};
use sinte_core::drums::{DrumParamId, PatternIndex, PatternRows};
use sinte_preset::drums::format::parse_row;
use sinte_preset::drums::{DrumKit, kit_to_json};
use sinte_preset::studio::Sound;
use sinte_preset::validate_name;

/// Claves de las filas de un patrón, en el orden de las pistas de la caja.
pub const TRACK_KEYS: [&str; DRUM_TRACKS] = [
    "kick",
    "snare",
    "clap",
    "closed_hat",
    "open_hat",
    "low_tom",
    "high_tom",
    "rim",
];
/// Compases por defecto de `drums_render`.
pub const DEFAULT_RENDER_BARS: u64 = 4;
/// Compases como mucho de `drums_render`.
pub const MAX_DRUM_BARS: u64 = 64;

/// `drums_save_kit`.
pub const SAVE_KIT: Tool = Tool {
    name: "drums_save_kit",
    description: "Guarda un kit de Sinte Drums (caja de ritmos de 8 pistas con secuenciador de 16 \
        pasos y 16 patrones) en <carpeta>/drums/<name>.json, en el formato que abre Sinte Drums. \
        Parte de `base` (de la carpeta o de fábrica: Init, 808 Basic, Boom Bap, House, Electro), \
        aplica `params` (sonido, mezcla, tempo y swing; ver list_parameters con program = \"drums\") \
        y reemplaza los patrones listados. Cada fila tiene 16 caracteres: '.' apagado, 'x' golpe, \
        'X' acento; un paso es una semicorchea.",
    read_only: false,
    schema: save_schema,
    run: save_kit,
};

/// `drums_render`.
pub const RENDER: Tool = Tool {
    name: "drums_render",
    description: "Toca un patrón de un kit de Sinte Drums durante `bars` compases y lo guarda como \
        WAV estéreo en <carpeta>/wav/. Usa el swing del kit. Máximo 60 s.",
    read_only: false,
    schema: render_schema,
    run: render,
};

fn rows_schema() -> Value {
    let row = json!({ "type": "string", "pattern": "^[.xX]{16}$" });
    let properties: serde_json::Map<String, Value> = TRACK_KEYS
        .iter()
        .map(|k| ((*k).to_owned(), row.clone()))
        .collect();
    json!({ "type": "object", "properties": properties, "additionalProperties": false })
}

fn save_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": name_schema("Nombre del kit"),
            "base": { "type": "string", "description": "Kit de partida (de la carpeta o de fábrica). Sin él, un kit vacío." },
            "params": params_schema("drums"),
            "patterns": {
                "type": "array", "maxItems": DRUM_PATTERNS,
                "description": "Patrones a reemplazar. Las filas que faltan quedan apagadas.",
                "items": {
                    "type": "object",
                    "properties": {
                        "number": { "type": "integer", "minimum": 1, "maximum": DRUM_PATTERNS },
                        "rows": rows_schema()
                    },
                    "required": ["number", "rows"],
                    "additionalProperties": false
                }
            },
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
                "kit": { "type": "string", "description": "Kit de Sinte Drums (de la carpeta o de fábrica)" },
                "pattern": { "type": "integer", "minimum": 1, "maximum": DRUM_PATTERNS, "description": "Patrón (por defecto, el que tiene elegido el kit)" },
                "bars": { "type": "integer", "minimum": 1, "maximum": MAX_DRUM_BARS, "default": DEFAULT_RENDER_BARS },
                "tempo": tempo_schema("el del kit"),
            }),
            render_properties("el nombre del kit"),
        ]),
        "required": ["kit"],
        "additionalProperties": false
    })
}

/// Lee un patrón `{number, rows}` y lo deja en `kit`.
fn apply_pattern(kit: &mut DrumKit, value: &Value) -> ToolResult<()> {
    let pattern = as_object(value, "cada patrón")?;
    only(pattern, &["number", "rows"])?;
    let max_pattern = u64::try_from(DRUM_PATTERNS).unwrap_or(u64::MAX);
    let number = integer(
        pattern.get("number").unwrap_or(&Value::Null),
        "number",
        1,
        max_pattern,
    )?;
    let rows_arg = pattern
        .get("rows")
        .ok_or_else(|| ToolError::new(format!("al patrón {number} le falta «rows»")))?;
    let rows_arg = as_object(rows_arg, "«rows»")?;
    only(rows_arg, &TRACK_KEYS)?;
    let mut rows: PatternRows = [0; DRUM_TRACKS];
    for (slot, key) in rows.iter_mut().zip(TRACK_KEYS) {
        if let Some(row) = rows_arg.get(key) {
            *slot = row.as_str().and_then(parse_row).ok_or_else(|| {
                ToolError::new(format!(
                    "la fila «{key}» del patrón {number} debe tener 16 caracteres entre '.', 'x' y 'X'"
                ))
            })?;
        }
    }
    let index = usize::try_from(number - 1).unwrap_or(usize::MAX);
    if let Some(slot) = kit.patterns.get_mut(index) {
        *slot = rows;
    }
    Ok(())
}

fn save_kit(workspace: &Workspace, args: &Args) -> ToolResult<Value> {
    only(args, &["name", "base", "params", "patterns", "overwrite"])?;
    let name = validate_name(text(args, "name")?)?;
    let mut kit = match opt_text(args, "base")? {
        Some(base) => workspace.drum_kit(base)?,
        None => DrumKit::defaults(""),
    };
    kit.name.clone_from(&name);
    let warnings = match opt_object(args, "params")? {
        Some(p) => params::apply(p, DrumParamId::in_preset, |id, v| kit.params.set(id, v))?,
        None => Vec::new(),
    };
    for pattern in opt_array(args, "patterns", DRUM_PATTERNS)?.unwrap_or_default() {
        apply_pattern(&mut kit, pattern)?;
    }
    let path = workspace.write_text(
        FileKind::Drums,
        &name,
        &kit_to_json(&kit),
        flag(args, "overwrite", false)?,
    )?;
    Ok(written(&path, &warnings))
}

fn render(workspace: &Workspace, args: &Args) -> ToolResult<Value> {
    let mut keys = vec!["kit", "pattern", "bars", "tempo"];
    keys.extend(RENDER_KEYS);
    only(args, &keys)?;
    let mut kit = workspace.drum_kit(text(args, "kit")?)?;
    let max_pattern = u64::try_from(DRUM_PATTERNS).unwrap_or(u64::MAX);
    if let Some(number) = opt_integer(args, "pattern", 1, max_pattern)? {
        let index = PatternIndex::new(usize::try_from(number - 1).unwrap_or(usize::MAX))
            .ok_or_else(|| ToolError::new("«pattern» fuera de rango"))?;
        kit.params
            .set(DrumParamId::Pattern, f32::from(index.number() - 1));
    }
    let bars = opt_integer(args, "bars", 1, MAX_DRUM_BARS)?.unwrap_or(DEFAULT_RENDER_BARS);
    let tempo = tempo(args, kit.params.get(DrumParamId::Tempo))?;
    let options = RenderOptions::from_args(args, &kit.name)?;
    let frames = frames_for_ticks(bars * TICKS_PER_BAR, tempo, options.sample_rate);
    let project = single_track_project(Sound::Drums { kit, seq: true }, tempo, Vec::new(), bars)?;
    render_to_wav(
        workspace,
        &project,
        frames,
        &options,
        MAX_INSTRUMENT_RENDER_SECONDS,
    )
}
