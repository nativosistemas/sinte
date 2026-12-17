//! Herramientas de Sinte Studio: `studio_save_project` y `studio_export`.

use super::{Tool, merge, name_schema, notes_schema, overwrite_schema, render_properties, written};
use crate::args::{
    Args, array, as_object, flag, integer, only, opt_array, opt_number, opt_text, text,
};
use crate::error::{ToolError, ToolResult};
use crate::notes::{MAX_TOOL_NOTES, parse_note};
use crate::params::to_f32;
use crate::render::{MAX_SONG_RENDER_SECONDS, RENDER_KEYS, RenderOptions, render_to_wav};
use crate::workspace::{FileKind, Workspace};
use serde_json::{Value, json};
use sinte_core::constants::{STUDIO_MAX_BARS, STUDIO_MAX_CLIPS, STUDIO_MAX_TRACKS, TICKS_PER_BAR};
use sinte_core::singer::{Lyric, analyze};
use sinte_core::studio::{Clip, StudioParamId, TrackIndex, TrackKind};
use sinte_preset::studio::render::song_frames;
use sinte_preset::studio::{Project, Sound, TrackState};
use sinte_preset::validate_name;

/// Clave de `kind` de cada tipo de pista en la herramienta.
const KIND_KEYS: [(&str, TrackKind); 4] = [
    ("osc", TrackKind::Sinte),
    ("drums", TrackKind::Drums),
    ("sampler", TrackKind::Sampler),
    ("voz", TrackKind::Singer),
];

/// `studio_save_project`.
pub const SAVE_PROJECT: Tool = Tool {
    name: "studio_save_project",
    description: "Guarda un proyecto de Sinte Studio (estudio de hasta 8 pistas de Osc, Drums, \
        Sampler o Voz con clips en una línea de tiempo) en <carpeta>/projects/<name>.json, en el \
        formato que abre Sinte Studio. Cada pista usa un sonido (preset o kit, de la carpeta o de \
        fábrica). Los clips se ubican por compás (1 = el primero) y sus notas van en negras desde \
        el inicio del clip. Una pista de drums con `seq` = true toca su patrón durante toda la \
        canción; sus notas disparan golpes por el mapa General MIDI (36 bombo, 38 caja, 42 \
        charles…). Los clips de una pista voz llevan `lyric`: una sílaba por nota, en orden.",
    read_only: false,
    schema: save_schema,
    run: save_project,
};

/// `studio_export`.
pub const EXPORT: Tool = Tool {
    name: "studio_export",
    description: "Exporta un proyecto guardado de Sinte Studio a WAV estéreo en <carpeta>/wav/, \
        como el botón EXPORT del estudio: desde el compás 1 hasta el final del último clip, más la \
        cola, sin metrónomo. Máximo 300 s.",
    read_only: false,
    schema: export_schema,
    run: export,
};

fn save_schema() -> Value {
    let volume = StudioParamId::MASTER_VOLUME.spec();
    let tempo = StudioParamId::TEMPO.spec();
    json!({
        "type": "object",
        "properties": {
            "name": name_schema("Nombre del proyecto"),
            "tempo": { "type": "number", "minimum": tempo.min, "maximum": tempo.max, "default": tempo.default },
            "master_volume": { "type": "number", "minimum": volume.min, "maximum": volume.max, "default": volume.default },
            "tracks": {
                "type": "array", "minItems": 1, "maxItems": STUDIO_MAX_TRACKS,
                "items": {
                    "type": "object",
                    "properties": {
                        "kind": { "type": "string", "enum": KIND_KEYS.map(|(k, _)| k) },
                        "sound": { "type": "string", "description": "Preset o kit de ese programa (por defecto, Init)" },
                        "volume": { "type": "number", "minimum": 0, "maximum": 2 },
                        "pan": { "type": "number", "minimum": -1, "maximum": 1 },
                        "mute": { "type": "boolean" },
                        "solo": { "type": "boolean" },
                        "seq": { "type": "boolean", "description": "Solo drums: el secuenciador del kit toca toda la canción (defecto true)" }
                    },
                    "required": ["kind"],
                    "additionalProperties": false
                }
            },
            "clips": {
                "type": "array", "maxItems": STUDIO_MAX_CLIPS,
                "items": {
                    "type": "object",
                    "properties": {
                        "track": { "type": "integer", "minimum": 1, "maximum": STUDIO_MAX_TRACKS },
                        "start_bar": { "type": "integer", "minimum": 1, "maximum": STUDIO_MAX_BARS },
                        "bars": { "type": "integer", "minimum": 1, "maximum": STUDIO_MAX_BARS },
                        "notes": notes_schema("Notas del clip, desde su inicio"),
                        "lyric": { "type": "string", "description": "Solo pistas voz: letra del clip (una sílaba por nota)" }
                    },
                    "required": ["track", "start_bar", "bars"],
                    "additionalProperties": false
                }
            },
            "overwrite": overwrite_schema()
        },
        "required": ["name", "tracks"],
        "additionalProperties": false
    })
}

fn export_schema() -> Value {
    json!({
        "type": "object",
        "properties": merge(&[
            json!({ "project": { "type": "string", "description": "Proyecto de <carpeta>/projects/" } }),
            render_properties("el nombre del proyecto"),
        ]),
        "required": ["project"],
        "additionalProperties": false
    })
}

/// Número en el rango de un parámetro del estudio.
fn studio_number(args: &Args, key: &str, id: StudioParamId) -> ToolResult<Option<f32>> {
    let spec = id.spec();
    Ok(opt_number(args, key, f64::from(spec.min), f64::from(spec.max))?.map(to_f32))
}

/// Lee una pista.
fn parse_track(workspace: &Workspace, value: &Value, slot: TrackIndex) -> ToolResult<TrackState> {
    let n = slot.number();
    let track = as_object(value, "cada pista")?;
    only(
        track,
        &["kind", "sound", "volume", "pan", "mute", "solo", "seq"],
    )?;
    let kind_key = text(track, "kind")?;
    let kind = KIND_KEYS
        .iter()
        .find(|(k, _)| *k == kind_key)
        .map(|(_, kind)| *kind)
        .ok_or_else(|| {
            ToolError::new(format!(
                "pista {n}: «kind» debe ser osc, drums, sampler o voz"
            ))
        })?;
    let sound_name = opt_text(track, "sound")?.unwrap_or("Init");
    let with_track = |e: ToolError| ToolError::new(format!("pista {n}: {e}"));
    let sound = match kind {
        TrackKind::Sinte => Sound::Sinte(workspace.osc_preset(sound_name).map_err(with_track)?),
        TrackKind::Drums => Sound::Drums {
            kit: workspace.drum_kit(sound_name).map_err(with_track)?,
            seq: flag(track, "seq", true)?,
        },
        TrackKind::Sampler => {
            Sound::Sampler(workspace.sampler_preset(sound_name).map_err(with_track)?)
        }
        TrackKind::Singer => {
            Sound::Singer(workspace.singer_preset(sound_name).map_err(with_track)?)
        }
    };
    if kind != TrackKind::Drums && track.contains_key("seq") {
        return Err(ToolError::new(format!(
            "pista {n}: «seq» solo vale en pistas drums"
        )));
    }
    let mut state = TrackState::new(kind);
    state.sound = sound;
    if let Some(v) = studio_number(track, "volume", StudioParamId::volume(slot))? {
        state.volume = v;
    }
    if let Some(v) = studio_number(track, "pan", StudioParamId::pan(slot))? {
        state.pan = v;
    }
    state.mute = flag(track, "mute", false)?;
    state.solo = flag(track, "solo", false)?;
    Ok(state)
}

/// Lee un clip.
fn parse_clip(value: &Value, index: usize, kinds: &[TrackKind]) -> ToolResult<Clip> {
    let tracks = kinds.len();
    let n = index + 1;
    let clip = as_object(value, "cada clip")?;
    only(clip, &["track", "start_bar", "bars", "notes", "lyric"])?;
    let get = |key: &str| clip.get(key).unwrap_or(&Value::Null);
    let max_track = u64::try_from(tracks).unwrap_or(u64::MAX);
    let track = integer(get("track"), "track", 1, max_track)
        .map_err(|e| ToolError::new(format!("clip {n}: {e}")))?;
    let start_bar = integer(get("start_bar"), "start_bar", 1, STUDIO_MAX_BARS)
        .map_err(|e| ToolError::new(format!("clip {n}: {e}")))?;
    let bars = integer(get("bars"), "bars", 1, STUDIO_MAX_BARS)
        .map_err(|e| ToolError::new(format!("clip {n}: {e}")))?;
    let notes = opt_array(clip, "notes", MAX_TOOL_NOTES)?
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(i, v)| parse_note(v, i))
        .collect::<ToolResult<Vec<_>>>()
        .map_err(|e| ToolError::new(format!("clip {n}: {e}")))?;
    let slot = TrackIndex::new(usize::try_from(track - 1).unwrap_or(usize::MAX))
        .ok_or_else(|| ToolError::new(format!("clip {n}: pista inválida")))?;
    let lyric = match opt_text(clip, "lyric")? {
        None => None,
        Some(_) if kinds.get(slot.get()) != Some(&TrackKind::Singer) => {
            return Err(ToolError::new(format!(
                "clip {n}: «lyric» solo vale en pistas voz"
            )));
        }
        Some(text) => {
            let lyric = Lyric::parse(text).map_err(|e| ToolError::new(format!("clip {n}: {e}")))?;
            analyze(&lyric).map_err(|e| ToolError::new(format!("clip {n}: {e}")))?;
            Some(lyric)
        }
    };
    Clip::new(
        slot,
        (start_bar - 1) * TICKS_PER_BAR,
        bars * TICKS_PER_BAR,
        notes,
    )
    .map(|c| c.with_lyric(lyric))
    .map_err(|e| ToolError::new(format!("clip {n}: {e}")))
}

fn save_project(workspace: &Workspace, args: &Args) -> ToolResult<Value> {
    only(
        args,
        &[
            "name",
            "tempo",
            "master_volume",
            "tracks",
            "clips",
            "overwrite",
        ],
    )?;
    let name = validate_name(text(args, "name")?)?;
    let mut project = Project::empty(name.clone());
    if let Some(tempo) = studio_number(args, "tempo", StudioParamId::TEMPO)? {
        project.tempo = tempo;
    }
    if let Some(volume) = studio_number(args, "master_volume", StudioParamId::MASTER_VOLUME)? {
        project.master_volume = volume;
    }
    for (i, value) in array(args, "tracks", 1, STUDIO_MAX_TRACKS)?
        .iter()
        .enumerate()
    {
        let slot = TrackIndex::new(i).ok_or_else(|| ToolError::new("demasiadas pistas"))?;
        project.tracks.push(parse_track(workspace, value, slot)?);
    }
    let kinds: Vec<TrackKind> = project.tracks.iter().map(|t| t.sound.kind()).collect();
    for (i, value) in opt_array(args, "clips", STUDIO_MAX_CLIPS)?
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        let clip = parse_clip(value, i, &kinds)?;
        project
            .arrangement
            .add(clip)
            .map_err(|e| ToolError::new(format!("clip {}: {e}", i + 1)))?;
    }
    // El estudio debe poder abrirlo: se valida con su propio lector antes de escribir.
    let json = project.to_json();
    Project::from_json(&json)
        .map_err(|e| ToolError::new(format!("el proyecto no es válido: {e}")))?;
    let path = workspace.write_text(
        FileKind::Studio,
        &name,
        &json,
        flag(args, "overwrite", false)?,
    )?;
    Ok(written(&path, &[]))
}

fn export(workspace: &Workspace, args: &Args) -> ToolResult<Value> {
    let mut keys = vec!["project"];
    keys.extend(RENDER_KEYS);
    only(args, &keys)?;
    let project = workspace.project(text(args, "project")?)?;
    if project.arrangement.is_empty() {
        return Err(ToolError::new(format!(
            "el proyecto «{}» no tiene clips que exportar",
            project.name
        )));
    }
    let options = RenderOptions::from_args(args, &project.name)?;
    let frames = song_frames(&project, options.sample_rate);
    render_to_wav(
        workspace,
        &project,
        frames,
        &options,
        MAX_SONG_RENDER_SECONDS,
    )
}
