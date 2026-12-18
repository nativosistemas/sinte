//! Herramientas de Sinte Voz (spec 022): `voz_save_preset`, `voz_save_score` y `voz_render`.

use super::{
    Tool, merge, name_schema, notes_schema, overwrite_schema, params_schema, render_properties,
    tempo, tempo_schema, written,
};
use crate::args::{Args, flag, only, opt_object, opt_text, text};
use crate::error::{ToolError, ToolResult};
use crate::notes::{end_tick, parse_notes};
use crate::params;
use crate::render::{
    MAX_SONG_RENDER_SECONDS, RENDER_KEYS, RenderOptions, frames_for_ticks, render_to_wav,
};
use crate::workspace::{FileKind, Workspace};
use serde_json::{Value, json};
use sinte_core::singer::{Dialect, Lyric, SingerParamId, SungSyllable, analyze, assign};
use sinte_preset::singer::{
    LyricOrigin, Score, ScoreSound, SingerPreset, analyze_logged, singer_to_json,
};
use sinte_preset::validate_name;

/// Tempo por defecto de una partitura.
const DEFAULT_SCORE_TEMPO: f32 = 120.0;

/// `voz_save_preset`.
pub const SAVE_PRESET: Tool = Tool {
    name: "voz_save_preset",
    description: "Guarda un preset de Sinte Voz (voz cantada por síntesis de formantes, en \
        español) en <carpeta>/voz/<name>.json, en el formato que abre Sinte Voz. Parte de `base` \
        (de la carpeta o de fábrica: Init, Tenor, Soprano, Susurro) y aplica `params` (ver \
        list_parameters con program = \"voz\"): tensión, aire, formantes, vocal, dialecto \
        (neutro o rioplatense), vibrato, portamento, envolvente y efectos. El preset no guarda letra.",
    read_only: false,
    schema: save_schema,
    run: save_preset,
};

/// `voz_save_score`.
pub const SAVE_SCORE: Tool = Tool {
    name: "voz_save_score",
    description: "Guarda una partitura de Sinte Voz (notas + letra en español) en \
        <carpeta>/voz/scores/<name>.json. La letra se escribe como texto normal y se reparte \
        sobre las notas en orden, una sílaba por nota: `-` suelto alarga la vocal anterior \
        (melisma), `_` une dos sílabas en una nota (la_a-mo) y `-` o `/` dentro de una palabra \
        cortan sílabas a mano (ca-sa). Devuelve cómo quedó cada nota (sílaba y fonemas) para \
        revisarlo sin renderizar.",
    read_only: false,
    schema: save_score_schema,
    run: save_score,
};

/// `voz_render`.
pub const RENDER: Tool = Tool {
    name: "voz_render",
    description: "Canta una partitura de Sinte Voz y la guarda como WAV estéreo en <carpeta>/wav/. \
        Da `score` (una partitura de <carpeta>/voz/scores/) o la partitura en línea (`lyric`, \
        `notes` y, si se quiere, `tempo`, `sound` y `dialect`). Usa el mismo motor que Sinte \
        Studio. Máximo 300 s.",
    read_only: false,
    schema: render_schema,
    run: render,
};

fn dialect_schema() -> Value {
    json!({ "type": "string", "enum": Dialect::ALL.map(Dialect::key),
            "description": "Reemplaza el DIALECT del sonido" })
}

fn score_properties() -> Value {
    json!({
        "lyric": { "type": "string", "minLength": 1, "maxLength": 4096, "description": "Letra en español" },
        "notes": notes_schema("Notas (una sílaba por nota, en orden de inicio)"),
        "tempo": tempo_schema("120"),
        "sound": { "type": "string", "description": "Preset de Sinte Voz (de la carpeta o de fábrica; por defecto, Init)" },
        "dialect": dialect_schema(),
    })
}

fn save_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": name_schema("Nombre del preset"),
            "base": { "type": "string", "description": "Preset de partida (de la carpeta o de fábrica). Sin él, Init." },
            "params": params_schema("voz"),
            "overwrite": overwrite_schema()
        },
        "required": ["name"],
        "additionalProperties": false
    })
}

fn save_score_schema() -> Value {
    json!({
        "type": "object",
        "properties": merge(&[
            json!({ "name": name_schema("Nombre de la partitura"), "overwrite": overwrite_schema() }),
            score_properties(),
        ]),
        "required": ["name", "lyric", "notes"],
        "additionalProperties": false
    })
}

fn render_schema() -> Value {
    json!({
        "type": "object",
        "properties": merge(&[
            json!({ "score": { "type": "string", "description": "Partitura de <carpeta>/voz/scores/" } }),
            score_properties(),
            render_properties("el nombre de la partitura"),
        ]),
        "additionalProperties": false
    })
}

fn save_preset(workspace: &Workspace, args: &Args) -> ToolResult<Value> {
    only(args, &["name", "base", "params", "overwrite"])?;
    let name = validate_name(text(args, "name")?)?;
    let mut preset = match opt_text(args, "base")? {
        Some(base) => workspace.singer_preset(base)?,
        None => SingerPreset::defaults(""),
    };
    preset.name.clone_from(&name);
    let warnings = match opt_object(args, "params")? {
        Some(p) => params::apply(p, |_: SingerParamId| true, |id, v| preset.set(id, v))?,
        None => Vec::new(),
    };
    let path = workspace.write_text(
        FileKind::Voz,
        &name,
        &singer_to_json(&preset),
        flag(args, "overwrite", false)?,
    )?;
    Ok(written(&path, &warnings))
}

/// Partitura en línea a partir de los argumentos.
fn inline_score(workspace: &Workspace, args: &Args, name: &str) -> ToolResult<Score> {
    let lyric = Lyric::parse(text(args, "lyric")?).map_err(|e| ToolError::new(e.to_string()))?;
    analyze(&lyric).map_err(|e| ToolError::new(e.to_string()))?;
    let notes = parse_notes(args, 1)?;
    let sound = opt_text(args, "sound")?.unwrap_or("Init");
    // Comprueba que el sonido existe antes de escribir o renderizar.
    workspace.singer_preset(sound)?;
    let dialect = match opt_text(args, "dialect")? {
        Some(key) => Some(
            Dialect::from_key(key)
                .ok_or_else(|| ToolError::new("«dialect» debe ser «neutro» o «rioplatense»"))?,
        ),
        None => None,
    };
    Ok(Score {
        name: name.to_owned(),
        tempo: tempo(args, DEFAULT_SCORE_TEMPO)?,
        sound: ScoreSound::Preset(sound.to_owned()),
        dialect,
        lyric,
        notes,
        engine: None,
        bank: None,
    })
}

/// Cómo quedó la letra sobre las notas: `[{note_index, text, phonemes}]`.
fn syllables_report(score: &Score) -> ToolResult<(Vec<Value>, Vec<String>)> {
    let analysis = analyze_logged(&score.lyric, LyricOrigin::Mcp)
        .map_err(|e| ToolError::new(e.to_string()))?;
    let starts: Vec<(u64, u8)> = score
        .notes
        .iter()
        .map(|n| (n.offset, n.note.value()))
        .collect();
    let assignment = assign(&analysis, &starts);
    let dialect = score.dialect.unwrap_or_default();
    let report = assignment
        .syllables
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let (text, phonemes) = match s {
                Some(SungSyllable::Syllable(s)) => (s.text().to_owned(), s.ipa(dialect)),
                Some(SungSyllable::Melisma) => ("-".to_owned(), "~".to_owned()),
                None => (String::new(), "(vocal de VOWEL)".to_owned()),
            };
            json!({ "note_index": i + 1, "text": text, "phonemes": phonemes })
        })
        .collect();
    let mut warnings: Vec<String> = analysis.warnings.iter().map(ToString::to_string).collect();
    if assignment.unsung > 0 {
        warnings.push(format!("{} sílabas quedaron sin nota", assignment.unsung));
    }
    Ok((report, warnings))
}

fn save_score(workspace: &Workspace, args: &Args) -> ToolResult<Value> {
    only(
        args,
        &[
            "name",
            "lyric",
            "notes",
            "tempo",
            "sound",
            "dialect",
            "overwrite",
        ],
    )?;
    let name = validate_name(text(args, "name")?)?;
    let score = inline_score(workspace, args, &name)?;
    let (syllables, warnings) = syllables_report(&score)?;
    let path = workspace.write_text(
        FileKind::Score,
        &name,
        &score.to_json(),
        flag(args, "overwrite", false)?,
    )?;
    let mut result = written(&path, &warnings);
    if let Some(map) = result.as_object_mut() {
        map.insert("syllables".into(), Value::Array(syllables));
    }
    Ok(result)
}

fn render(workspace: &Workspace, args: &Args) -> ToolResult<Value> {
    let mut keys = vec!["score", "lyric", "notes", "tempo", "sound", "dialect"];
    keys.extend(RENDER_KEYS);
    only(args, &keys)?;
    let score = match (opt_text(args, "score")?, args.contains_key("lyric")) {
        (Some(name), false) => workspace.score(name)?,
        (None, true) => inline_score(workspace, args, "voz")?,
        _ => {
            return Err(ToolError::new(
                "da «score» (una partitura guardada) o «lyric» y «notes» (en línea), no ambos",
            ));
        }
    };
    let preset = match &score.sound {
        ScoreSound::Preset(name) => workspace.singer_preset(name)?,
        ScoreSound::Params(preset) => preset.clone(),
    };
    let default_output = if score.name.is_empty() {
        "voz"
    } else {
        &score.name
    };
    let options = RenderOptions::from_args(args, default_output)?;
    let frames = frames_for_ticks(end_tick(&score.notes), score.tempo, options.sample_rate);
    let project = score
        .to_project(&preset)
        .map_err(|e| ToolError::new(e.to_string()))?;
    render_to_wav(
        workspace,
        &project,
        frames,
        &options,
        MAX_SONG_RENDER_SECONDS,
    )
}
