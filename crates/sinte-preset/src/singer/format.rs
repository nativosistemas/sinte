//! Formato JSON `sinte-voz-preset` v1 (spec 022, contracts/file-formats.md):
//!
//! ```json
//! { "format": "sinte-voz-preset", "version": 1, "name": "Tenor",
//!   "params": { "tension": 0.6, "vowel": "a", "dialect": "rioplatense", "vibrato": 35 } }
//! ```
//!
//! Las claves de `params` son [`SingerParamId::key`] y siguen las reglas de Sinte (ausente ⇒
//! defecto, desconocida ⇒ aviso, fuera de rango ⇒ saturada). VOWEL y DIALECT se guardan por su
//! clave de texto. El preset nunca guarda la letra (FR-2214).

use crate::PresetError;
use crate::format::{DecodedOf, MAX_PRESET_BYTES, PresetFormat, json_number, to_f32};
use serde_json::{Map, Value};
use sinte_core::singer::params::{VOWELS, default_values};
use sinte_core::singer::{Dialect, SingerParamId};
use sinte_core::{ParamStoreOf, ParamTable};

/// Identificador del formato.
pub const SINGER_FORMAT_ID: &str = "sinte-voz-preset";
/// Versión del formato que se escribe y la máxima que se lee.
pub const SINGER_FORMAT_VERSION: u64 = 1;
/// Tolerancia relativa al comparar valores (detección de "modificado").
const MATCH_TOLERANCE: f32 = 1e-5;
/// Claves de las vocales de VOWEL, en orden de índice.
const VOWEL_KEYS: [&str; 5] = ["a", "e", "i", "o", "u"];

/// Un sonido de la voz: nombre y parámetros.
#[derive(Debug, Clone, PartialEq)]
pub struct SingerPreset {
    /// Nombre visible.
    pub name: String,
    /// Valores ya saneados, indexados por [`SingerParamId::index`].
    pub values: [f32; SingerParamId::COUNT],
}

impl SingerPreset {
    /// Preset con los valores por defecto.
    pub fn defaults(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            values: default_values(),
        }
    }

    /// Captura el estado actual del panel.
    pub fn from_store(name: impl Into<String>, store: &ParamStoreOf<SingerParamId>) -> Self {
        Self {
            name: name.into(),
            values: SingerParamId::ALL.map(|id| store.get(id)),
        }
    }

    /// Valor de un parámetro.
    pub fn get(&self, id: SingerParamId) -> f32 {
        self.values
            .get(id.index())
            .copied()
            .unwrap_or(id.spec().default)
    }

    /// Fija un parámetro (saneado; un valor no finito toma el valor por defecto).
    pub fn set(&mut self, id: SingerParamId, value: f32) {
        let spec = id.spec();
        if let Some(slot) = self.values.get_mut(id.index()) {
            *slot = spec.sanitize(value).unwrap_or(spec.default);
        }
    }

    /// Aplica los parámetros al panel.
    pub fn apply(&self, store: &ParamStoreOf<SingerParamId>) {
        for id in SingerParamId::ALL {
            let _ = store.set(id, self.get(id));
        }
    }

    /// `true` si `values` coincide con los parámetros del preset.
    pub fn matches(&self, values: &[f32; SingerParamId::COUNT]) -> bool {
        self.values
            .iter()
            .zip(values)
            .all(|(a, b)| (a - b).abs() <= MATCH_TOLERANCE * a.abs().max(1.0))
    }
}

/// Formato `sinte-voz-preset` (spec 022).
#[derive(Debug, Clone, Copy, Default)]
pub struct SingerFormat;

impl PresetFormat for SingerFormat {
    type Preset = SingerPreset;

    fn name(preset: &SingerPreset) -> &str {
        &preset.name
    }

    fn set_name(preset: &mut SingerPreset, name: String) {
        preset.name = name;
    }

    fn to_json(preset: &SingerPreset) -> String {
        singer_to_json(preset)
    }

    fn from_json(text: &str) -> Result<DecodedOf<SingerPreset>, PresetError> {
        singer_from_json(text)
    }
}

/// Índice de una opción saneada (`0..=4`).
fn option_index(value: f32) -> usize {
    // Valor ya saneado a un entero pequeño no negativo.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = value.round().clamp(0.0, 255.0) as usize;
    index
}

/// Valor JSON de un parámetro: VOWEL y DIALECT por su clave, el resto como número.
pub fn param_value(id: SingerParamId, value: f32) -> Value {
    match id {
        SingerParamId::Vowel => {
            Value::from(VOWEL_KEYS.get(option_index(value)).copied().unwrap_or("a"))
        }
        SingerParamId::Dialect => Value::from(
            Dialect::from_index(u8::try_from(option_index(value)).unwrap_or(0))
                .unwrap_or_default()
                .key(),
        ),
        _ => json_number(value),
    }
}

/// Valor numérico de un parámetro leído del JSON (`None` si no se entiende). VOWEL y DIALECT
/// aceptan su clave de texto (sin distinguir mayúsculas) o su índice.
pub fn read_param(id: SingerParamId, value: &Value) -> Option<f32> {
    if let Some(text) = value.as_str() {
        let text = text.trim().to_lowercase();
        return match id {
            SingerParamId::Vowel => VOWEL_KEYS
                .iter()
                .position(|k| *k == text)
                .and_then(|i| u8::try_from(i).ok())
                .map(f32::from),
            SingerParamId::Dialect => Dialect::from_key(&text).map(|d| f32::from(d.index())),
            _ => None,
        };
    }
    value.as_f64().map(to_f32)
}

/// Serializa un preset de la voz (JSON legible).
pub fn singer_to_json(preset: &SingerPreset) -> String {
    let params: Map<String, Value> = SingerParamId::ALL
        .iter()
        .map(|id| (id.key().to_owned(), param_value(*id, preset.get(*id))))
        .collect();
    let mut root = Map::new();
    root.insert("format".into(), Value::from(SINGER_FORMAT_ID));
    root.insert("version".into(), Value::from(SINGER_FORMAT_VERSION));
    root.insert("name".into(), Value::from(preset.name.as_str()));
    root.insert("params".into(), Value::Object(params));
    let mut text = serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default();
    text.push('\n');
    text
}

/// Aplica un objeto `params` a un preset y devuelve los avisos.
pub fn apply_params(preset: &mut SingerPreset, params: &Map<String, Value>) -> Vec<String> {
    let mut warnings = Vec::new();
    for (key, value) in params {
        let Some(id) = SingerParamId::from_key(key) else {
            warnings.push(format!("parámetro desconocido «{key}» ignorado"));
            continue;
        };
        match read_param(id, value) {
            Some(number) => {
                let spec = id.spec();
                if number < spec.min || number > spec.max {
                    warnings.push(format!("«{key}» fuera de rango: se satura"));
                }
                preset.set(id, number);
            }
            None => warnings.push(format!(
                "«{key}» no es un valor válido: se usa el valor por defecto"
            )),
        }
    }
    warnings
}

/// Lee un preset de la voz.
///
/// # Errors
/// [`PresetError::TooLarge`], [`PresetError::Json`], [`PresetError::WrongFormat`],
/// [`PresetError::UnsupportedVersion`] o [`PresetError::MissingParams`].
pub fn singer_from_json(text: &str) -> Result<DecodedOf<SingerPreset>, PresetError> {
    if u64::try_from(text.len()).unwrap_or(u64::MAX) > MAX_PRESET_BYTES {
        return Err(PresetError::TooLarge);
    }
    let root: Value =
        serde_json::from_str(text).map_err(|e| PresetError::Json(e.line(), e.column()))?;
    singer_from_value(&root)
}

/// Lee un preset de la voz ya parseado (también lo usa el proyecto del Studio).
///
/// # Errors
/// Los de [`singer_from_json`] salvo los de texto.
pub fn singer_from_value(root: &Value) -> Result<DecodedOf<SingerPreset>, PresetError> {
    if root.get("format").and_then(Value::as_str) != Some(SINGER_FORMAT_ID) {
        return Err(PresetError::WrongFormat);
    }
    let version = root
        .get("version")
        .and_then(Value::as_u64)
        .ok_or(PresetError::WrongFormat)?;
    if version == 0 || version > SINGER_FORMAT_VERSION {
        return Err(PresetError::UnsupportedVersion(version));
    }
    let params = root
        .get("params")
        .and_then(Value::as_object)
        .ok_or(PresetError::MissingParams)?;
    let name = root.get("name").and_then(Value::as_str).unwrap_or_default();
    let mut preset = SingerPreset::defaults(name);
    let warnings = apply_params(&mut preset, params);
    Ok(DecodedOf { preset, warnings })
}

/// Vocal de VOWEL que corresponde a una clave (`"a"`…`"u"`).
pub fn vowel_index(key: &str) -> Option<usize> {
    VOWEL_KEYS.iter().position(|k| *k == key)
}

/// Comprobación de que la tabla de vocales coincide con la del core.
const _: () = assert!(VOWEL_KEYS.len() == VOWELS.len());

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SingerPreset {
        let mut p = SingerPreset::defaults("Prueba");
        p.set(SingerParamId::Tension, 0.7);
        p.set(SingerParamId::Vowel, 3.0);
        p.set(SingerParamId::Dialect, 0.0);
        p.set(SingerParamId::Vibrato, 42.5);
        p.set(SingerParamId::Formant, -0.125);
        p
    }

    #[test]
    fn roundtrip_is_exact() {
        let p = sample();
        let text = singer_to_json(&p);
        assert!(text.contains("\"vowel\": \"o\""));
        assert!(text.contains("\"dialect\": \"neutro\""));
        assert!(!text.contains("lyric"));
        let back = singer_from_json(&text).unwrap();
        assert_eq!(back.warnings, Vec::<String>::new());
        assert_eq!(back.preset, p);
    }

    #[test]
    fn rules_of_sinte_presets() {
        let text = r#"{"format":"sinte-voz-preset","version":1,"name":"X",
            "params":{"tension":7,"vowel":"U","dialect":"RIOPLATENSE","nada":1,"vibrato":"mucho"}}"#;
        let d = singer_from_json(text).unwrap();
        assert!((d.preset.get(SingerParamId::Tension) - 1.0).abs() < f32::EPSILON);
        assert!((d.preset.get(SingerParamId::Vowel) - 4.0).abs() < f32::EPSILON);
        assert!((d.preset.get(SingerParamId::Dialect) - 1.0).abs() < f32::EPSILON);
        assert_eq!(d.warnings.len(), 3);
        assert_eq!(
            singer_from_json(r#"{"format":"sinte-voz-preset","version":2,"params":{}}"#),
            Err(PresetError::UnsupportedVersion(2))
        );
        assert_eq!(
            singer_from_json(r#"{"format":"sinte-preset","version":1,"params":{}}"#),
            Err(PresetError::WrongFormat)
        );
        assert_eq!(
            singer_from_json(r#"{"format":"sinte-voz-preset","version":1}"#),
            Err(PresetError::MissingParams)
        );
    }

    #[test]
    fn missing_params_take_their_default() {
        let d =
            singer_from_json(r#"{"format":"sinte-voz-preset","version":1,"params":{}}"#).unwrap();
        assert_eq!(d.preset.values, default_values());
        assert!(d.preset.matches(&default_values()));
    }
}
