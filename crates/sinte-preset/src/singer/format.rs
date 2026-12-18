//! Formato JSON `sinte-voz-preset` v1 (spec 022) y v2 (spec 023, contracts/file-formats.md):
//!
//! ```json
//! { "format": "sinte-voz-preset", "version": 1, "name": "Tenor",
//!   "params": { "tension": 0.6, "vowel": "a", "dialect": "rioplatense", "vibrato": 35 } }
//! ```
//!
//! Las claves de `params` son [`SingerParamId::key`] y siguen las reglas de Sinte (ausente ⇒
//! defecto, desconocida ⇒ aviso, fuera de rango ⇒ saturada). VOWEL y DIALECT se guardan por su
//! clave de texto. El preset nunca guarda la letra (FR-2214).
//!
//! La v2 (spec 023) suma ENGINE por su clave (`"formantes"`/`"banco"`) y `bank`: la carpeta del
//! banco de voz y su esquema. Se escribe v2 solo si hace falta (banco o ENGINE=banco): los presets
//! de la 022 siguen saliendo idénticos.

use crate::PresetError;
use crate::format::{DecodedOf, MAX_PRESET_BYTES, PresetFormat, json_number, to_f32};
use serde_json::{Map, Value};
use sinte_core::singer::params::{VOWELS, default_values};
use sinte_core::singer::{AliasScheme, Dialect, EngineChoice, SingerParamId};
use sinte_core::{ParamStoreOf, ParamTable};

/// Identificador del formato.
pub const SINGER_FORMAT_ID: &str = "sinte-voz-preset";
/// Versión del formato que se escribe y la máxima que se lee.
pub const SINGER_FORMAT_VERSION: u64 = 2;
/// Versión que se escribe cuando el preset no usa nada de la v2.
const SINGER_FORMAT_VERSION_V1: u64 = 1;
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
    /// Banco de voz (spec 023), si tiene.
    pub bank: Option<BankRef>,
}

/// Dónde está un banco de voz y con qué esquema se leen sus alias (spec 023).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankRef {
    /// Carpeta, tal como se guardó: relativa al archivo que la nombra o absoluta.
    pub path: String,
    /// Esquema forzado; `None` = detección automática.
    pub scheme: Option<AliasScheme>,
}

impl BankRef {
    /// Carpeta del banco: `path` absoluta, o relativa a `base` (la carpeta del archivo).
    pub fn resolve(&self, base: Option<&std::path::Path>) -> std::path::PathBuf {
        let path = std::path::Path::new(&self.path);
        match base {
            Some(base) if path.is_relative() => base.join(path),
            _ => path.to_path_buf(),
        }
    }

    /// Objeto JSON `{"path": …, "scheme": …}`.
    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("path".into(), Value::from(self.path.as_str()));
        if let Some(scheme) = self.scheme {
            map.insert("scheme".into(), Value::from(scheme.key()));
        }
        Value::Object(map)
    }

    /// Lee el objeto `bank`; `None` y un aviso si no se entiende.
    pub fn from_value(value: &Value, warnings: &mut Vec<String>) -> Option<Self> {
        let Some(path) = value
            .get("path")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|p| !p.is_empty() && p.len() <= 4096)
        else {
            warnings.push("«bank» sin carpeta válida: se ignora".to_owned());
            return None;
        };
        let scheme = match value.get("scheme").and_then(Value::as_str) {
            None => None,
            Some(key) => {
                let scheme = AliasScheme::from_key(key.trim());
                if scheme.is_none() {
                    warnings.push(format!(
                        "esquema de banco desconocido «{key}»: se detecta solo"
                    ));
                }
                scheme
            }
        };
        Some(Self {
            path: path.to_owned(),
            scheme,
        })
    }
}

impl SingerPreset {
    /// Preset con los valores por defecto.
    pub fn defaults(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            values: default_values(),
            bank: None,
        }
    }

    /// Captura el estado actual del panel.
    pub fn from_store(name: impl Into<String>, store: &ParamStoreOf<SingerParamId>) -> Self {
        Self {
            name: name.into(),
            values: SingerParamId::ALL.map(|id| store.get(id)),
            bank: None,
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

/// `true` si el preset necesita la v2 del formato (banco o ENGINE=banco).
pub fn needs_v2(preset: &SingerPreset) -> bool {
    preset.bank.is_some()
        || EngineChoice::from_index(option_index(preset.get(SingerParamId::Engine)))
            == EngineChoice::Bank
}

/// Valor JSON de un parámetro: VOWEL, DIALECT y ENGINE por su clave, el resto como número.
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
        SingerParamId::Engine => Value::from(EngineChoice::from_index(option_index(value)).key()),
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
            SingerParamId::Engine => EngineChoice::from_key(&text).map(|e| match e {
                EngineChoice::Formant => 0.0,
                EngineChoice::Bank => 1.0,
            }),
            _ => None,
        };
    }
    value.as_f64().map(to_f32)
}

/// Serializa un preset de la voz (JSON legible).
pub fn singer_to_json(preset: &SingerPreset) -> String {
    let v2 = needs_v2(preset);
    let mut root = Map::new();
    root.insert("format".into(), Value::from(SINGER_FORMAT_ID));
    root.insert(
        "version".into(),
        Value::from(if v2 {
            SINGER_FORMAT_VERSION
        } else {
            SINGER_FORMAT_VERSION_V1
        }),
    );
    root.insert("name".into(), Value::from(preset.name.as_str()));
    root.insert("params".into(), Value::Object(params_object(preset)));
    if let Some(bank) = &preset.bank {
        root.insert("bank".into(), bank.to_value());
    }
    let mut text = serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default();
    text.push('\n');
    text
}

/// Objeto `params` de un preset. ENGINE solo aparece en la v2 (los archivos de la 022 no cambian).
pub fn params_object(preset: &SingerPreset) -> Map<String, Value> {
    let v2 = needs_v2(preset);
    SingerParamId::ALL
        .iter()
        .filter(|id| v2 || **id != SingerParamId::Engine)
        .map(|id| (id.key().to_owned(), param_value(*id, preset.get(*id))))
        .collect()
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
    let mut warnings = apply_params(&mut preset, params);
    if let Some(bank) = root.get("bank").filter(|b| !b.is_null()) {
        preset.bank = BankRef::from_value(bank, &mut warnings);
    }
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
            singer_from_json(r#"{"format":"sinte-voz-preset","version":3,"params":{}}"#),
            Err(PresetError::UnsupportedVersion(3))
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

    #[test]
    fn presets_without_bank_still_write_v1_without_engine() {
        let text = singer_to_json(&sample());
        assert!(text.contains("\"version\": 1"));
        assert!(!text.contains("engine"));
        assert!(!text.contains("bank"));
    }

    #[test]
    fn v2_roundtrips_engine_and_bank() {
        let mut p = sample();
        p.set(SingerParamId::Engine, 1.0);
        p.bank = Some(BankRef {
            path: "../bancos/Camila".into(),
            scheme: Some(AliasScheme::JaVcv),
        });
        let text = singer_to_json(&p);
        assert!(text.contains("\"version\": 2"));
        assert!(text.contains("\"engine\": \"banco\""));
        assert!(text.contains("\"scheme\": \"ja-vcv\""));
        let back = singer_from_json(&text).unwrap();
        assert_eq!(back.warnings, Vec::<String>::new());
        assert_eq!(back.preset, p);
        // Solo ENGINE=banco, sin banco: también v2.
        p.bank = None;
        assert!(singer_to_json(&p).contains("\"version\": 2"));
    }

    #[test]
    fn bad_bank_objects_warn_and_are_ignored() {
        let text = r#"{"format":"sinte-voz-preset","version":2,"name":"x","params":{},
            "bank":{"path":"b","scheme":"klingon"}}"#;
        let d = singer_from_json(text).unwrap();
        assert_eq!(d.preset.bank.as_ref().unwrap().scheme, None);
        assert_eq!(d.warnings.len(), 1);
        let text = r#"{"format":"sinte-voz-preset","version":2,"name":"x","params":{},
            "bank":{"path":""}}"#;
        let d = singer_from_json(text).unwrap();
        assert!(d.preset.bank.is_none());
        assert_eq!(d.warnings.len(), 1);
        let base = std::path::Path::new("/presets");
        let rel = BankRef {
            path: "b".into(),
            scheme: None,
        };
        assert_eq!(rel.resolve(Some(base)), base.join("b"));
    }
}
