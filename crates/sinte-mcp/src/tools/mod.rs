//! Registro de herramientas (contrato `contracts/mcp-tools.md`): nombre, descripción, esquema
//! JSON de los argumentos y la función que la atiende.

pub mod drums;
pub mod files;
pub mod osc;
pub mod sampler;
pub mod studio;
pub mod voz;

use crate::args::{Args, opt_number};
use crate::error::{ToolError, ToolResult};
use crate::workspace::Workspace;
use serde_json::{Value, json};
use sinte_core::constants::TICKS_PER_BAR;
use sinte_core::studio::{Clip, ClipNote, StudioParamId, TrackIndex};
use sinte_preset::studio::{Project, Sound, TrackState};

/// Una herramienta.
#[derive(Clone, Copy)]
pub struct Tool {
    /// Nombre estable.
    pub name: &'static str,
    /// Qué hace (lo lee el asistente para decidir cuándo usarla).
    pub description: &'static str,
    /// `true` si solo lee.
    pub read_only: bool,
    /// Esquema JSON de los argumentos.
    pub schema: fn() -> Value,
    /// La función.
    pub run: fn(&Workspace, &Args) -> ToolResult<Value>,
}

impl std::fmt::Debug for Tool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tool")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl Tool {
    /// Descripción para `tools/list`.
    pub fn descriptor(&self) -> Value {
        json!({
            "name": self.name,
            "description": self.description,
            "inputSchema": (self.schema)(),
            "annotations": {
                "readOnlyHint": self.read_only,
                // Con `overwrite: true` una escritura reemplaza un archivo.
                "destructiveHint": !self.read_only,
                "idempotentHint": self.read_only,
                "openWorldHint": false,
            },
        })
    }
}

/// Todas las herramientas, en el orden en que se listan.
pub const TOOLS: [Tool; 13] = [
    files::LIST_FILES,
    files::LIST_PARAMETERS,
    osc::SAVE_PRESET,
    osc::RENDER,
    drums::SAVE_KIT,
    drums::RENDER,
    sampler::SAVE_PRESET,
    sampler::RENDER,
    voz::SAVE_PRESET,
    voz::SAVE_SCORE,
    voz::RENDER,
    studio::SAVE_PROJECT,
    studio::EXPORT,
];

/// Herramienta por nombre.
pub fn find(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

// --- Esquemas comunes -------------------------------------------------------------------------

/// Esquema de un nombre de archivo.
pub(crate) fn name_schema(what: &str) -> Value {
    json!({
        "type": "string", "minLength": 1, "maxLength": 48,
        "description": format!("{what}: 1–48 caracteres; letras, dígitos, espacio y - _ ( ) .")
    })
}

/// Esquema de un objeto de parámetros.
pub(crate) fn params_schema(program: &str) -> Value {
    json!({
        "type": "object",
        "description": format!(
            "Parámetros por clave (ver list_parameters con program = \"{program}\"): un número, o \
             el nombre de la opción en los parámetros con opciones. Fuera de rango se satura."
        ),
        "additionalProperties": { "type": ["number", "string"] }
    })
}

/// Esquema de una lista de notas.
pub(crate) fn notes_schema(what: &str) -> Value {
    json!({
        "type": "array", "maxItems": crate::notes::MAX_TOOL_NOTES,
        "description": what,
        "items": {
            "type": "object",
            "properties": {
                "note": { "type": "integer", "minimum": 0, "maximum": 127, "description": "Nota MIDI (60 = C4)" },
                "start": { "type": "number", "minimum": 0, "description": "Inicio en negras (pulsos)" },
                "length": { "type": "number", "exclusiveMinimum": 0, "description": "Duración en negras" },
                "velocity": { "type": "integer", "minimum": 1, "maximum": 127, "default": 100 }
            },
            "required": ["note", "start", "length"],
            "additionalProperties": false
        }
    })
}

/// Propiedades comunes de las herramientas que renderizan.
pub(crate) fn render_properties(output_default: &str) -> Value {
    json!({
        "output": name_schema(&format!("Nombre del WAV en <carpeta>/wav/ (por defecto, {output_default})")),
        "sample_rate": { "type": "integer", "enum": [44100, 48000, 88200, 96000], "default": 48000 },
        "tail_seconds": { "type": "number", "minimum": 0, "maximum": crate::render::MAX_TAIL_SECONDS, "default": crate::render::DEFAULT_TAIL_SECONDS,
                          "description": "Segundos de cola tras el final (reverb, delay, release)" },
        "overwrite": overwrite_schema()
    })
}

/// Esquema de `overwrite`.
pub(crate) fn overwrite_schema() -> Value {
    json!({
        "type": "boolean", "default": false,
        "description": "Reemplazar el archivo si ya existe. Pregunta al usuario antes de usarlo."
    })
}

/// Esquema del tempo.
pub(crate) fn tempo_schema(default: &str) -> Value {
    let spec = StudioParamId::TEMPO.spec();
    json!({ "type": "number", "minimum": spec.min, "maximum": spec.max,
            "description": format!("Tempo en BPM (por defecto, {default})") })
}

/// Junta propiedades de varios objetos JSON.
pub(crate) fn merge(parts: &[Value]) -> Value {
    let mut all = serde_json::Map::new();
    for part in parts {
        if let Some(map) = part.as_object() {
            all.extend(map.clone());
        }
    }
    Value::Object(all)
}

// --- Ayudas comunes ---------------------------------------------------------------------------

/// Tempo de los argumentos, en el rango del estudio.
pub(crate) fn tempo(args: &Args, default: f32) -> ToolResult<f32> {
    let spec = StudioParamId::TEMPO.spec();
    Ok(
        opt_number(args, "tempo", f64::from(spec.min), f64::from(spec.max))?
            .map_or(default, crate::params::to_f32),
    )
}

/// Proyecto de una sola pista con un clip desde el compás 1 que cubre `notes` (o `bars` compases
/// si no hay notas): así renderizan los instrumentos (research R2).
pub(crate) fn single_track_project(
    sound: Sound,
    tempo: f32,
    notes: Vec<ClipNote>,
    bars: u64,
) -> ToolResult<Project> {
    let end = crate::notes::end_tick(&notes);
    let length = end.div_ceil(TICKS_PER_BAR).max(bars).max(1) * TICKS_PER_BAR;
    let mut project = Project::empty("sinte-mcp");
    project.tempo = tempo;
    let mut track = TrackState::new(sound.kind());
    track.sound = sound;
    project.tracks.push(track);
    let slot = TrackIndex::new(0).ok_or_else(|| ToolError::new("pista inválida"))?;
    let clip = Clip::new(slot, 0, length, notes).map_err(|e| ToolError::new(e.to_string()))?;
    project
        .arrangement
        .add(clip)
        .map_err(|e| ToolError::new(e.to_string()))?;
    Ok(project)
}

/// Respuesta de una escritura.
pub(crate) fn written(path: &std::path::Path, warnings: &[String]) -> Value {
    json!({ "path": path.display().to_string(), "warnings": warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_schemas_are_objects() {
        for (i, tool) in TOOLS.iter().enumerate() {
            assert!(
                TOOLS[i + 1..].iter().all(|t| t.name != tool.name),
                "{}",
                tool.name
            );
            let d = tool.descriptor();
            assert_eq!(d["inputSchema"]["type"], "object", "{}", tool.name);
            assert_ne!(tool.description, "");
            assert_eq!(find(tool.name).map(|t| t.name), Some(tool.name));
        }
        assert!(find("nada").is_none());
    }
}
