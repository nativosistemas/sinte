//! Notas de las herramientas (`{note, start, length, velocity}`, en negras) → notas de clip en
//! ticks. Único punto con conversiones con pérdida de este crate (Principio II).

use crate::args::{Args, as_object, integer, number, only};
use crate::error::{ToolError, ToolResult};
use serde_json::Value;
use sinte_core::Note;
use sinte_core::constants::{STUDIO_MAX_TICKS, TICKS_PER_BEAT};
use sinte_core::studio::ClipNote;

/// Notas como mucho por llamada a una herramienta.
pub const MAX_TOOL_NOTES: usize = 4_096;
/// Velocidad por defecto.
pub const DEFAULT_VELOCITY: u8 = 100;

/// Negras → ticks, redondeando. `None` si no es finito, es negativo o pasa del máximo del estudio.
pub fn beats_to_ticks(beats: f64) -> Option<u64> {
    #[allow(clippy::cast_precision_loss)]
    let max_beats = (STUDIO_MAX_TICKS / TICKS_PER_BEAT) as f64;
    if !(beats.is_finite() && (0.0..=max_beats).contains(&beats)) {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let ticks = (beats * TICKS_PER_BEAT as f64).round();
    // 0 ≤ ticks ≤ STUDIO_MAX_TICKS (< 2²¹): cabe en u64 sin pérdida.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ticks = ticks as u64;
    Some(ticks)
}

/// Una nota de la lista (`index` empieza en 1, para los mensajes).
///
/// # Errors
/// [`ToolError`] que dice qué nota y qué campo están mal.
pub fn parse_note(value: &Value, index: usize) -> ToolResult<ClipNote> {
    let what = format!("la nota {index}");
    let fields = as_object(value, &what)?;
    only(fields, &["note", "start", "length", "velocity"])
        .map_err(|e| ToolError::new(format!("{what}: {e}")))?;
    let at = |e: ToolError| ToolError::new(format!("{what}: {e}"));
    let get = |key: &str| {
        fields
            .get(key)
            .ok_or_else(|| ToolError::new(format!("{what}: falta «{key}»")))
    };
    let note = integer(get("note")?, "note", 0, 127).map_err(at)?;
    let velocity = match fields.get("velocity") {
        None | Some(Value::Null) => u64::from(DEFAULT_VELOCITY),
        Some(v) => integer(v, "velocity", 1, 127).map_err(at)?,
    };
    let beats = |key: &str| -> ToolResult<f64> {
        #[allow(clippy::cast_precision_loss)]
        let max = (STUDIO_MAX_TICKS / TICKS_PER_BEAT) as f64;
        number(get(key)?, key, 0.0, max).map_err(at)
    };
    let start = beats("start")?;
    let length = beats("length")?;
    if length <= 0.0 {
        return Err(ToolError::new(format!(
            "{what}: «length» debe ser mayor que 0"
        )));
    }
    let too_far = || ToolError::new(format!("{what}: pasa del final máximo de una canción"));
    let offset = beats_to_ticks(start).ok_or_else(too_far)?;
    let length = beats_to_ticks(length).ok_or_else(too_far)?.max(1);
    Ok(ClipNote {
        offset,
        length,
        note: u8::try_from(note)
            .ok()
            .and_then(Note::new)
            .ok_or_else(|| ToolError::new(format!("{what}: nota fuera de 0–127")))?,
        velocity: u8::try_from(velocity).unwrap_or(DEFAULT_VELOCITY),
    })
}

/// Lista `notes` de los argumentos (entre `min` y [`MAX_TOOL_NOTES`] notas).
///
/// # Errors
/// [`ToolError`] si falta, es demasiado larga o alguna nota no es válida.
pub fn parse_notes(args: &Args, min: usize) -> ToolResult<Vec<ClipNote>> {
    crate::args::array(args, "notes", min, MAX_TOOL_NOTES)?
        .iter()
        .enumerate()
        .map(|(i, value)| parse_note(value, i + 1))
        .collect()
}

/// Tick en el que termina la última nota (0 sin notas).
pub fn end_tick(notes: &[ClipNote]) -> u64 {
    notes.iter().map(ClipNote::end).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn beats_become_ticks() {
        assert_eq!(beats_to_ticks(0.0), Some(0));
        assert_eq!(beats_to_ticks(1.0), Some(960));
        assert_eq!(beats_to_ticks(0.25), Some(240));
        assert_eq!(beats_to_ticks(1.0 / 3.0), Some(320));
        assert_eq!(beats_to_ticks(-1.0), None);
        assert_eq!(beats_to_ticks(f64::NAN), None);
        assert_eq!(beats_to_ticks(1e12), None);
    }

    #[test]
    fn a_note_is_validated_field_by_field() {
        let n = parse_note(&json!({"note": 60, "start": 1, "length": 0.5}), 1).unwrap();
        assert_eq!(
            (n.offset, n.length, n.note.value(), n.velocity),
            (960, 480, 60, 100)
        );
        let tiny = parse_note(&json!({"note": 60, "start": 0, "length": 0.0001}), 1).unwrap();
        assert_eq!(tiny.length, 1, "nunca menos de un tick");
        for (bad, why) in [
            (json!({"note": 128, "start": 0, "length": 1}), "note"),
            (json!({"note": 60, "start": -1, "length": 1}), "start"),
            (json!({"note": 60, "start": 0, "length": 0}), "length"),
            (
                json!({"note": 60, "start": 0, "length": 1, "velocity": 0}),
                "velocity",
            ),
            (json!({"note": 60, "start": 0}), "length"),
            (
                json!({"note": 60, "start": 0, "length": 1, "vel": 3}),
                "vel",
            ),
            (json!(60), "objeto"),
        ] {
            let error = parse_note(&bad, 7).unwrap_err().0;
            assert!(
                error.contains("la nota 7") && error.contains(why),
                "{error}"
            );
        }
    }

    #[test]
    fn note_lists_have_limits() {
        let args = |notes: Value| json!({ "notes": notes }).as_object().cloned().unwrap();
        let one =
            json!([{"note": 60, "start": 0, "length": 1}, {"note": 64, "start": 2, "length": 2}]);
        let notes = parse_notes(&args(one), 1).unwrap();
        assert_eq!(end_tick(&notes), 4 * 960);
        assert!(parse_notes(&args(json!([])), 1).is_err());
        let many: Vec<Value> = (0..=MAX_TOOL_NOTES)
            .map(|_| json!({"note": 60, "start": 0, "length": 1}))
            .collect();
        assert!(parse_notes(&args(Value::Array(many)), 1).is_err());
        assert_eq!(end_tick(&[]), 0);
    }
}
