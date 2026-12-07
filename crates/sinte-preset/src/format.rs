//! Formato de archivo de preset (FR-401, FR-402):
//!
//! ```json
//! { "format": "sinte-preset", "version": 1, "name": "Pluck Bass",
//!   "params": { "waveform": 4, "cutoff": 180, "resonance": 0.35 } }
//! ```
//!
//! Las claves de `params` son [`ParamId::key`]. Al leer, una clave ausente toma su valor por
//! defecto (compatibilidad con presets antiguos) y una desconocida se ignora con aviso.

use crate::PresetError;
use serde_json::{Map, Number, Value};
use sinte_core::{ParamId, ParamStore};

/// Identificador del formato.
pub const FORMAT_ID: &str = "sinte-preset";
/// Versión del formato que se escribe y la máxima que se lee.
pub const FORMAT_VERSION: u64 = 1;
/// Tamaño máximo de un archivo de preset, en bytes.
pub const MAX_PRESET_BYTES: u64 = 64 * 1024;
/// Tolerancia relativa al comparar valores (detección de "modificado").
const MATCH_TOLERANCE: f32 = 1e-5;

/// Un sonido: nombre y el valor de cada parámetro (indexado por [`ParamId::index`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    /// Nombre visible.
    pub name: String,
    /// Valores ya saneados.
    pub values: [f32; ParamId::COUNT],
}

impl Preset {
    /// Preset con los valores por defecto de todos los parámetros.
    pub fn defaults(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            values: ParamId::ALL.map(|id| id.spec().default),
        }
    }

    /// Captura el estado actual del panel.
    pub fn from_store(name: impl Into<String>, store: &ParamStore) -> Self {
        Self {
            name: name.into(),
            values: store.values(),
        }
    }

    /// Valor de un parámetro.
    pub fn get(&self, id: ParamId) -> f32 {
        self.values
            .get(id.index())
            .copied()
            .unwrap_or(id.spec().default)
    }

    /// Fija un parámetro (saneado; un valor no finito toma el valor por defecto).
    pub fn set(&mut self, id: ParamId, value: f32) {
        let spec = id.spec();
        if let Some(slot) = self.values.get_mut(id.index()) {
            *slot = spec.sanitize(value).unwrap_or(spec.default);
        }
    }

    /// Aplica el preset al panel (el audio lo recoge en el siguiente bloque, suavizado).
    pub fn apply(&self, store: &ParamStore) {
        for id in ParamId::ALL {
            // Los valores ya están saneados: `set` solo podría rechazar uno no finito.
            let _ = store.set(id, self.get(id));
        }
    }

    /// `true` si `values` coincide con el preset (tolerancia relativa pequeña).
    pub fn matches(&self, values: &[f32; ParamId::COUNT]) -> bool {
        self.values
            .iter()
            .zip(values)
            .all(|(a, b)| (a - b).abs() <= MATCH_TOLERANCE * a.abs().max(1.0))
    }
}

/// Formato de archivo de un tipo de preset (spec 009, research R2): Sinte y la caja de
/// ritmos comparten biblioteca, límites y validación, cada uno con su formato.
pub trait PresetFormat {
    /// Preset en memoria.
    type Preset: Clone + std::fmt::Debug;
    /// Nombre visible del preset.
    fn name(preset: &Self::Preset) -> &str;
    /// Cambia el nombre del preset.
    fn set_name(preset: &mut Self::Preset, name: String);
    /// Serializa (JSON legible).
    fn to_json(preset: &Self::Preset) -> String;
    /// Lee y valida.
    ///
    /// # Errors
    /// Cualquier [`PresetError`] de formato.
    fn from_json(text: &str) -> Result<DecodedOf<Self::Preset>, PresetError>;
}

/// Formato `sinte-preset` (spec 005).
#[derive(Debug, Clone, Copy, Default)]
pub struct SinteFormat;

impl PresetFormat for SinteFormat {
    type Preset = Preset;

    fn name(preset: &Preset) -> &str {
        &preset.name
    }

    fn set_name(preset: &mut Preset, name: String) {
        preset.name = name;
    }

    fn to_json(preset: &Preset) -> String {
        to_json(preset)
    }

    fn from_json(text: &str) -> Result<Decoded, PresetError> {
        from_json(text)
    }
}

/// Resultado de leer un preset de Sinte.
pub type Decoded = DecodedOf<Preset>;

/// Resultado de leer un preset: el preset y los avisos no fatales.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedOf<P> {
    /// Preset leído.
    pub preset: P,
    /// Avisos (claves desconocidas, valores no numéricos…).
    pub warnings: Vec<String>,
}

/// Número JSON con la representación más corta de un `f32` (`0.8`, no `0.800000011920929`).
pub(crate) fn json_number(value: f32) -> Value {
    value
        .to_string()
        .parse::<f64>()
        .ok()
        .and_then(Number::from_f64)
        .map_or(Value::Null, Value::Number)
}

/// `f64` del JSON → `f32` del parámetro. Único cast con pérdida del formato: el valor se
/// sanea (rango del parámetro) justo después.
pub(crate) fn to_f32(value: f64) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let narrowed = value as f32;
    narrowed
}

/// Serializa un preset (JSON legible, claves ordenadas).
pub fn to_json(preset: &Preset) -> String {
    let params: Map<String, Value> = ParamId::ALL
        .iter()
        .map(|id| (id.key().to_owned(), json_number(preset.get(*id))))
        .collect();
    let mut root = Map::new();
    root.insert("format".into(), Value::from(FORMAT_ID));
    root.insert("version".into(), Value::from(FORMAT_VERSION));
    root.insert("name".into(), Value::from(preset.name.as_str()));
    root.insert("params".into(), Value::Object(params));
    let mut text = serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default();
    text.push('\n');
    text
}

/// Lee un preset.
///
/// # Errors
/// [`PresetError::TooLarge`], [`PresetError::Json`], [`PresetError::WrongFormat`],
/// [`PresetError::UnsupportedVersion`] o [`PresetError::MissingParams`].
pub fn from_json(text: &str) -> Result<Decoded, PresetError> {
    if u64::try_from(text.len()).unwrap_or(u64::MAX) > MAX_PRESET_BYTES {
        return Err(PresetError::TooLarge);
    }
    let root: Value =
        serde_json::from_str(text).map_err(|e| PresetError::Json(e.line(), e.column()))?;
    if root.get("format").and_then(Value::as_str) != Some(FORMAT_ID) {
        return Err(PresetError::WrongFormat);
    }
    let version = root
        .get("version")
        .and_then(Value::as_u64)
        .ok_or(PresetError::WrongFormat)?;
    if version == 0 || version > FORMAT_VERSION {
        return Err(PresetError::UnsupportedVersion(version));
    }
    let params = root
        .get("params")
        .and_then(Value::as_object)
        .ok_or(PresetError::MissingParams)?;
    let name = root.get("name").and_then(Value::as_str).unwrap_or_default();
    let mut preset = Preset::defaults(name);
    let mut warnings = Vec::new();
    for (key, value) in params {
        let Some(id) = ParamId::from_key(key) else {
            warnings.push(format!("parámetro desconocido «{key}» ignorado"));
            continue;
        };
        match value.as_f64() {
            Some(number) => preset.set(id, to_f32(number)),
            None => warnings.push(format!(
                "«{key}» no es un número: se usa el valor por defecto"
            )),
        }
    }
    Ok(Decoded { preset, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Preset {
        let mut p = Preset::defaults("Prueba");
        p.set(ParamId::Waveform, 4.0);
        p.set(ParamId::Cutoff, 432.1);
        p.set(ParamId::Volume, 0.8);
        p.set(ParamId::FilterEnvAmount, -0.35);
        p.set(ParamId::LfoRate, 0.07);
        p
    }

    #[test]
    fn roundtrip_is_exact_for_every_param() {
        let p = sample();
        let back = from_json(&to_json(&p)).unwrap();
        assert_eq!(back.warnings, Vec::<String>::new());
        assert_eq!(back.preset, p);
    }

    #[test]
    fn output_is_readable() {
        let text = to_json(&sample());
        assert!(text.contains("\"format\": \"sinte-preset\""));
        assert!(text.contains("\"volume\": 0.8"), "{text}");
        assert!(text.contains("\"cutoff\": 432.1"));
        for id in ParamId::ALL {
            assert!(text.contains(&format!("\"{}\"", id.key())));
        }
    }

    #[test]
    fn missing_keys_take_defaults_and_unknown_keys_warn() {
        let text = r#"{"format":"sinte-preset","version":1,"name":"Viejo",
            "params":{"cutoff":300,"wavetable":7,"volume":"alto"}}"#;
        let d = from_json(text).unwrap();
        assert!((d.preset.get(ParamId::Cutoff) - 300.0).abs() < 1e-3);
        assert_eq!(d.preset.get(ParamId::Resonance), 0.0, "ausente ⇒ defecto");
        assert!(
            (d.preset.get(ParamId::Volume) - 0.8).abs() < 1e-6,
            "no numérico ⇒ defecto"
        );
        assert_eq!(d.warnings.len(), 2, "{:?}", d.warnings);
        assert_eq!(d.preset.name, "Viejo");
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let text = r#"{"format":"sinte-preset","version":1,"params":{"cutoff":1e9,"pan":-7,"waveform":2.6}}"#;
        let p = from_json(text).unwrap().preset;
        assert!((p.get(ParamId::Cutoff) - 20_000.0).abs() < 1e-3);
        assert_eq!(p.get(ParamId::Pan), -1.0);
        assert_eq!(p.get(ParamId::Waveform), 3.0, "elección redondeada");
    }

    #[test]
    fn rejects_foreign_or_future_or_broken_files() {
        assert!(matches!(from_json("{"), Err(PresetError::Json(..))));
        assert_eq!(from_json("[]"), Err(PresetError::WrongFormat));
        assert_eq!(
            from_json(r#"{"format":"otro","version":1,"params":{}}"#),
            Err(PresetError::WrongFormat)
        );
        assert_eq!(
            from_json(r#"{"format":"sinte-preset","version":2,"params":{}}"#),
            Err(PresetError::UnsupportedVersion(2))
        );
        assert_eq!(
            from_json(r#"{"format":"sinte-preset","version":1}"#),
            Err(PresetError::MissingParams)
        );
        let huge = " ".repeat(70_000);
        assert_eq!(from_json(&huge), Err(PresetError::TooLarge));
    }

    #[test]
    fn store_roundtrip_and_modified_detection() {
        let store = ParamStore::new();
        let p = sample();
        p.apply(&store);
        assert!(p.matches(&store.values()));
        assert_eq!(Preset::from_store("x", &store).values, p.values);
        store.set(ParamId::Resonance, 0.5).unwrap();
        assert!(!p.matches(&store.values()));
    }
}
