//! Parámetros por clave (`{ "cutoff": 800, "waveform": "saw" }`) → valores saneados, y la tabla
//! de parámetros de `list_parameters`. Sirve para los tres instrumentos a través de
//! [`ParamTable`].

use crate::args::Args;
use crate::error::{ToolError, ToolResult};
use serde_json::{Value, json};
use sinte_core::{ParamKind, ParamTable, Unit};

/// Convierte el número de JSON al `f32` del parámetro. Único cast con pérdida del módulo: el valor
/// se sanea (rango del parámetro) justo después.
pub(crate) fn to_f32(value: f64) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let narrowed = value as f32;
    narrowed
}

/// Índice de la opción con esa etiqueta (sin distinguir mayúsculas).
fn choice_index<Id: ParamTable>(id: Id, label: &str) -> Option<f32> {
    let spec = id.spec();
    let wanted = label.trim();
    (0..=u8::MAX)
        .take_while(|i| f32::from(*i) <= spec.max)
        .find(|i| {
            id.choice_label(*i)
                .is_some_and(|l| l.eq_ignore_ascii_case(wanted))
        })
        .map(f32::from)
}

/// Opciones de un parámetro de tipo [`ParamKind::Choice`].
fn choice_labels<Id: ParamTable>(id: Id) -> Vec<&'static str> {
    let spec = id.spec();
    (0..=u8::MAX)
        .take_while(|i| f32::from(*i) <= spec.max)
        .filter_map(|i| id.choice_label(i))
        .collect()
}

/// Valor pedido para `id`: un número, o la etiqueta de una opción.
fn requested<Id: ParamTable>(id: Id, key: &str, value: &Value) -> ToolResult<f32> {
    match value {
        Value::Number(n) => n
            .as_f64()
            .filter(|v| v.is_finite())
            .map(to_f32)
            .filter(|v| v.is_finite())
            .ok_or_else(|| ToolError::new(format!("«{key}» debe ser un número finito"))),
        Value::String(label) if id.spec().kind == ParamKind::Choice => choice_index(id, label)
            .ok_or_else(|| {
                ToolError::new(format!(
                    "«{key}» no tiene la opción «{label}»; las opciones son: {}",
                    choice_labels(id).join(", ")
                ))
            }),
        _ => Err(ToolError::new(format!(
            "«{key}» debe ser un número{}",
            if id.spec().kind == ParamKind::Choice {
                " o el nombre de una opción"
            } else {
                ""
            }
        ))),
    }
}

/// Aplica `params` con `set` (valor ya saneado). `allowed` filtra los parámetros que se pueden
/// fijar (por ejemplo, `seq` no es parte de un kit). Devuelve los avisos de valores saturados.
///
/// # Errors
/// Clave desconocida, valor no numérico o etiqueta de opción inexistente.
pub fn apply<Id: ParamTable>(
    params: &Args,
    allowed: impl Fn(Id) -> bool,
    mut set: impl FnMut(Id, f32),
) -> ToolResult<Vec<String>> {
    let mut warnings = Vec::new();
    for (key, value) in params {
        let id = Id::from_key(key).filter(|id| allowed(*id)).ok_or_else(|| {
            ToolError::new(format!(
                "parámetro desconocido «{key}»; usa list_parameters para ver las claves"
            ))
        })?;
        let wanted = requested(id, key, value)?;
        let spec = id.spec();
        let value = spec
            .sanitize(wanted)
            .map_err(|_| ToolError::new(format!("«{key}» debe ser un número finito")))?;
        if wanted < spec.min || wanted > spec.max {
            warnings.push(format!(
                "«{key}» = {wanted} está fuera de {}–{}; quedó en {value}",
                spec.min, spec.max
            ));
        }
        set(id, value);
    }
    Ok(warnings)
}

const fn kind_key(kind: ParamKind) -> &'static str {
    match kind {
        ParamKind::Continuous => "continuous",
        ParamKind::Stepped => "stepped",
        ParamKind::Toggle => "toggle",
        ParamKind::Choice => "choice",
    }
}

const fn unit_key(unit: Unit) -> &'static str {
    match unit {
        Unit::None => "none",
        Unit::Semitones => "semitones",
        Unit::Cents => "cents",
        Unit::Percent => "fraction (0–1)",
        Unit::Decibels => "linear gain",
        Unit::Pan => "pan (-1 L, 0 C, 1 R)",
        Unit::Milliseconds => "ms",
        Unit::Hertz => "Hz",
        Unit::Bpm => "BPM",
        Unit::Note => "MIDI note (60 = C4)",
    }
}

/// Tabla de los parámetros que pasan `allowed`, para `list_parameters`.
pub fn table<Id: ParamTable>(allowed: impl Fn(Id) -> bool) -> Vec<Value> {
    Id::all()
        .iter()
        .copied()
        .filter(|id| allowed(*id))
        .map(|id| {
            let spec = id.spec();
            let mut entry = json!({
                "key": id.key(),
                "name": spec.name,
                "min": spec.min,
                "max": spec.max,
                "default": spec.default,
                "kind": kind_key(spec.kind),
                "unit": unit_key(spec.unit),
            });
            if spec.kind == ParamKind::Choice
                && let Some(map) = entry.as_object_mut()
            {
                map.insert("options".into(), json!(choice_labels(id)));
            }
            entry
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::ParamId;
    use sinte_core::drums::DrumParamId;
    use sinte_core::sampler::SamplerParamId;

    type Applied = (Vec<(ParamId, f32)>, Vec<String>);

    fn object(value: Value) -> Args {
        match value {
            Value::Object(map) => map,
            _ => Args::new(),
        }
    }

    fn apply_osc(params: Value) -> ToolResult<Applied> {
        let mut set = Vec::new();
        let warnings = apply(
            &object(params),
            |_: ParamId| true,
            |id, v| set.push((id, v)),
        )?;
        Ok((set, warnings))
    }

    #[test]
    fn numbers_and_option_labels_are_accepted() {
        let saw = choice_index(ParamId::Waveform, "saw").unwrap();
        let (set, warnings) = apply_osc(json!({"cutoff": 800, "waveform": "SAW"})).unwrap();
        assert_eq!(warnings, Vec::<String>::new());
        assert!(set.contains(&(ParamId::Cutoff, 800.0)));
        assert!(set.contains(&(ParamId::Waveform, saw)));
    }

    #[test]
    fn out_of_range_values_saturate_with_a_warning() {
        let max = ParamId::Resonance.spec().max;
        let (set, warnings) = apply_osc(json!({"resonance": 99})).unwrap();
        assert_eq!(set, vec![(ParamId::Resonance, max)]);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("«resonance»"));
    }

    #[test]
    fn bad_keys_values_and_labels_are_errors() {
        for (bad, why) in [
            (json!({"cutof": 1}), "desconocido"),
            (json!({"cutoff": "alto"}), "número"),
            (json!({"waveform": "trompeta"}), "opciones son"),
            (json!({"cutoff": true}), "número"),
            (json!({"cutoff": 1e300}), "finito"),
        ] {
            let error = apply_osc(bad).unwrap_err().0;
            assert!(error.contains(why), "{error}");
        }
    }

    #[test]
    fn filtered_parameters_are_unknown() {
        let error = apply(
            &object(json!({"seq": 1})),
            DrumParamId::in_preset,
            |_, _| {},
        )
        .unwrap_err();
        assert!(error.0.contains("desconocido"));
    }

    #[test]
    fn table_describes_every_allowed_parameter() {
        let osc = table(|_: ParamId| true);
        assert_eq!(osc.len(), ParamId::ALL.len());
        let waveform = osc.iter().find(|p| p["key"] == "waveform").unwrap();
        assert_eq!(waveform["kind"], "choice");
        assert!(waveform["options"].as_array().is_some_and(|o| o.len() > 1));
        let drums = table(DrumParamId::in_preset);
        assert!(drums.iter().all(|p| p["key"] != "seq"));
        let sampler = table(|_: SamplerParamId| true);
        assert!(sampler.iter().any(|p| p["key"] == "root"));
    }
}
