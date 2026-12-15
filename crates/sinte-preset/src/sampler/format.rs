//! Formato JSON `sinte-sampler-preset` v1 (contrato `preset-format.md`):
//!
//! ```json
//! { "format": "sinte-sampler-preset", "version": 1, "name": "Warm Pad",
//!   "params": { "root": 60, "mode": "loop", "crossfade": 0.2 },
//!   "sample": { "factory": "pad" } }
//! ```
//!
//! Las claves de `params` son [`SamplerParamId::key`] y siguen las reglas de Sinte (ausente ⇒
//! defecto, desconocida ⇒ aviso, fuera de rango ⇒ saturada). El preset nunca contiene audio:
//! `sample` es `null`, una ruta absoluta, un sample de fábrica o, desde la versión web (spec 017),
//! el nombre de un archivo cargado en el navegador (`{"browser": "voz.wav"}`).

use super::factory::FactorySample;
use super::loader::{SampleRef, is_browser_sample_name};
use crate::PresetError;
use crate::format::{DecodedOf, MAX_PRESET_BYTES, PresetFormat, json_number, to_f32};
use serde_json::{Map, Value};
use sinte_core::constants::MAX_SAMPLE_PATH_BYTES;
use sinte_core::sampler::params::default_values;
use sinte_core::sampler::{PlayMode, SamplerParamId};
use sinte_core::{ParamStoreOf, ParamTable};
use std::path::Path;

/// Identificador del formato.
pub const SAMPLER_FORMAT_ID: &str = "sinte-sampler-preset";
/// Versión del formato que se escribe y la máxima que se lee.
pub const SAMPLER_FORMAT_VERSION: u64 = 1;
/// Tolerancia relativa al comparar valores (detección de "modificado").
const MATCH_TOLERANCE: f32 = 1e-5;

/// Un sonido del sampler: nombre, parámetros y de dónde sale el sample.
#[derive(Debug, Clone, PartialEq)]
pub struct SamplerPreset {
    /// Nombre visible.
    pub name: String,
    /// Valores ya saneados, indexados por [`SamplerParamId::index`].
    pub values: [f32; SamplerParamId::COUNT],
    /// Sample (referencia, nunca audio).
    pub sample: SampleRef,
}

impl SamplerPreset {
    /// Preset con los valores por defecto y sin sample.
    pub fn defaults(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            values: default_values(),
            sample: SampleRef::None,
        }
    }

    /// Captura el estado actual del panel.
    pub fn from_store(
        name: impl Into<String>,
        store: &ParamStoreOf<SamplerParamId>,
        sample: SampleRef,
    ) -> Self {
        Self {
            name: name.into(),
            values: SamplerParamId::ALL.map(|id| store.get(id)),
            sample,
        }
    }

    /// Valor de un parámetro.
    pub fn get(&self, id: SamplerParamId) -> f32 {
        self.values
            .get(id.index())
            .copied()
            .unwrap_or(id.spec().default)
    }

    /// Fija un parámetro (saneado; un valor no finito toma el valor por defecto).
    pub fn set(&mut self, id: SamplerParamId, value: f32) {
        let spec = id.spec();
        if let Some(slot) = self.values.get_mut(id.index()) {
            *slot = spec.sanitize(value).unwrap_or(spec.default);
        }
    }

    /// Aplica los parámetros al panel (el sample lo carga el [`super::loader::SampleLoader`]).
    pub fn apply(&self, store: &ParamStoreOf<SamplerParamId>) {
        for id in SamplerParamId::ALL {
            // Los valores ya están saneados: `set` solo podría rechazar uno no finito.
            let _ = store.set(id, self.get(id));
        }
    }

    /// `true` si `values` coincide con los parámetros del preset (tolerancia relativa pequeña).
    pub fn matches(&self, values: &[f32; SamplerParamId::COUNT]) -> bool {
        self.values
            .iter()
            .zip(values)
            .all(|(a, b)| (a - b).abs() <= MATCH_TOLERANCE * a.abs().max(1.0))
    }
}

/// Formato `sinte-sampler-preset` (spec 014).
#[derive(Debug, Clone, Copy, Default)]
pub struct SamplerFormat;

impl PresetFormat for SamplerFormat {
    type Preset = SamplerPreset;

    fn name(preset: &SamplerPreset) -> &str {
        &preset.name
    }

    fn set_name(preset: &mut SamplerPreset, name: String) {
        preset.name = name;
    }

    fn to_json(preset: &SamplerPreset) -> String {
        sampler_to_json(preset)
    }

    fn from_json(text: &str) -> Result<DecodedOf<SamplerPreset>, PresetError> {
        sampler_from_json(text)
    }
}

/// Valor JSON de un parámetro: el modo con su etiqueta, el resto como número.
fn param_value(id: SamplerParamId, value: f32) -> Value {
    if id == SamplerParamId::Mode {
        let mode = if value >= 0.5 {
            PlayMode::Loop
        } else {
            PlayMode::OneShot
        };
        return Value::from(mode.key());
    }
    json_number(value)
}

/// Valor numérico de un parámetro leído del JSON (`None` si no se entiende).
fn read_param(id: SamplerParamId, value: &Value) -> Option<f32> {
    if id == SamplerParamId::Mode
        && let Some(text) = value.as_str()
    {
        return [PlayMode::OneShot, PlayMode::Loop]
            .into_iter()
            .find(|mode| mode.key() == text)
            .map(|mode| f32::from(mode.index()));
    }
    value.as_f64().map(to_f32)
}

fn sample_to_json(sample: &SampleRef) -> Value {
    let (key, value) = match sample {
        SampleRef::None => return Value::Null,
        SampleRef::Path(path) => ("path", path.as_str()),
        SampleRef::Factory(factory) => ("factory", factory.id()),
        SampleRef::Browser(name) => ("browser", name.as_str()),
    };
    let mut object = Map::new();
    object.insert(key.into(), Value::from(value));
    Value::Object(object)
}

fn sample_from_json(value: Option<&Value>) -> Result<SampleRef, PresetError> {
    let object = match value {
        None | Some(Value::Null) => return Ok(SampleRef::None),
        Some(Value::Object(object)) if object.len() == 1 => object,
        Some(_) => return Err(PresetError::InvalidSample("forma desconocida")),
    };
    if let Some(path) = object.get("path") {
        let path = path
            .as_str()
            .ok_or(PresetError::InvalidSample("la ruta no es texto"))?;
        if path.len() > MAX_SAMPLE_PATH_BYTES {
            return Err(PresetError::InvalidSample("ruta demasiado larga"));
        }
        if !Path::new(path).is_absolute() {
            return Err(PresetError::InvalidSample("la ruta no es absoluta"));
        }
        return Ok(SampleRef::Path(path.to_owned()));
    }
    if let Some(name) = object.get("browser") {
        return name
            .as_str()
            .filter(|name| is_browser_sample_name(name))
            .map(|name| SampleRef::Browser(name.to_owned()))
            .ok_or(PresetError::InvalidSample(
                "nombre de archivo del navegador no válido",
            ));
    }
    if let Some(id) = object.get("factory") {
        return id
            .as_str()
            .and_then(FactorySample::from_id)
            .map(SampleRef::Factory)
            .ok_or(PresetError::InvalidSample("sample de fábrica desconocido"));
    }
    Err(PresetError::InvalidSample("forma desconocida"))
}

/// Serializa un preset del sampler (JSON legible).
pub fn sampler_to_json(preset: &SamplerPreset) -> String {
    let params: Map<String, Value> = SamplerParamId::ALL
        .iter()
        .map(|id| (id.key().to_owned(), param_value(*id, preset.get(*id))))
        .collect();
    let mut root = Map::new();
    root.insert("format".into(), Value::from(SAMPLER_FORMAT_ID));
    root.insert("version".into(), Value::from(SAMPLER_FORMAT_VERSION));
    root.insert("name".into(), Value::from(preset.name.as_str()));
    root.insert("params".into(), Value::Object(params));
    root.insert("sample".into(), sample_to_json(&preset.sample));
    let mut text = serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default();
    text.push('\n');
    text
}

/// Lee un preset del sampler.
///
/// # Errors
/// [`PresetError::TooLarge`], [`PresetError::Json`], [`PresetError::WrongFormat`],
/// [`PresetError::UnsupportedVersion`], [`PresetError::MissingParams`] o
/// [`PresetError::InvalidSample`].
pub fn sampler_from_json(text: &str) -> Result<DecodedOf<SamplerPreset>, PresetError> {
    if u64::try_from(text.len()).unwrap_or(u64::MAX) > MAX_PRESET_BYTES {
        return Err(PresetError::TooLarge);
    }
    let root: Value =
        serde_json::from_str(text).map_err(|e| PresetError::Json(e.line(), e.column()))?;
    if root.get("format").and_then(Value::as_str) != Some(SAMPLER_FORMAT_ID) {
        return Err(PresetError::WrongFormat);
    }
    let version = root
        .get("version")
        .and_then(Value::as_u64)
        .ok_or(PresetError::WrongFormat)?;
    if version == 0 || version > SAMPLER_FORMAT_VERSION {
        return Err(PresetError::UnsupportedVersion(version));
    }
    let params = root
        .get("params")
        .and_then(Value::as_object)
        .ok_or(PresetError::MissingParams)?;
    let sample = sample_from_json(root.get("sample"))?;
    let name = root.get("name").and_then(Value::as_str).unwrap_or_default();
    let mut preset = SamplerPreset::defaults(name);
    preset.sample = sample;
    let mut warnings = Vec::new();
    for (key, value) in params {
        let Some(id) = SamplerParamId::from_key(key) else {
            warnings.push(format!("parámetro desconocido «{key}» ignorado"));
            continue;
        };
        match read_param(id, value) {
            Some(number) => preset.set(id, number),
            None => warnings.push(format!(
                "«{key}» no es un valor válido: se usa el valor por defecto"
            )),
        }
    }
    Ok(DecodedOf { preset, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::constants::MAX_BROWSER_SAMPLE_NAME_BYTES;

    fn absolute(name: &str) -> String {
        std::env::temp_dir().join(name).to_str().unwrap().to_owned()
    }

    fn sample() -> SamplerPreset {
        let mut p = SamplerPreset::defaults("Prueba");
        p.set(SamplerParamId::Root, 48.0);
        p.set(SamplerParamId::Mode, 1.0);
        p.set(SamplerParamId::LoopStart, 0.3);
        p.set(SamplerParamId::Crossfade, 0.25);
        p.set(SamplerParamId::Cutoff, 432.1);
        p.set(SamplerParamId::FilterEnvAmount, -0.35);
        p.sample = SampleRef::Path(absolute("voz.wav"));
        p
    }

    fn with_sample(sample: &str) -> String {
        format!(
            r#"{{"format":"sinte-sampler-preset","version":1,"name":"X","params":{{}},"sample":{sample}}}"#
        )
    }

    #[test]
    fn roundtrip_is_exact_for_every_param_and_sample_kind() {
        let mut p = sample();
        for source in [
            SampleRef::None,
            SampleRef::Path(absolute("voz.wav")),
            SampleRef::Factory(FactorySample::Bass),
        ] {
            p.sample = source;
            let back = sampler_from_json(&sampler_to_json(&p)).unwrap();
            assert_eq!(back.warnings, Vec::<String>::new());
            assert_eq!(back.preset, p);
        }
    }

    #[test]
    fn output_is_readable_with_the_mode_label() {
        let text = sampler_to_json(&sample());
        assert!(text.contains("\"format\": \"sinte-sampler-preset\""));
        assert!(text.contains("\"mode\": \"loop\""), "{text}");
        assert!(text.contains("\"cutoff\": 432.1"));
        for id in SamplerParamId::ALL {
            assert!(text.contains(&format!("\"{}\"", id.key())));
        }
        let mut p = sample();
        p.set(SamplerParamId::Mode, 0.0);
        p.sample = SampleRef::None;
        let text = sampler_to_json(&p);
        assert!(text.contains("\"mode\": \"one_shot\""));
        assert!(text.contains("\"sample\": null"));
    }

    #[test]
    fn the_mode_is_read_as_label_or_number() {
        for (value, mode) in [
            ("\"loop\"", 1.0),
            ("1", 1.0),
            ("\"one_shot\"", 0.0),
            ("0", 0.0),
        ] {
            let text = format!(
                r#"{{"format":"sinte-sampler-preset","version":1,"params":{{"mode":{value}}}}}"#
            );
            let decoded = sampler_from_json(&text).unwrap();
            assert!((decoded.preset.get(SamplerParamId::Mode) - mode).abs() < 1e-6);
            assert_eq!(decoded.warnings, Vec::<String>::new());
        }
        let text = r#"{"format":"sinte-sampler-preset","version":1,"params":{"mode":"ping"}}"#;
        let decoded = sampler_from_json(text).unwrap();
        assert_eq!(decoded.warnings.len(), 1);
        assert!(decoded.preset.get(SamplerParamId::Mode).abs() < 1e-6);
    }

    #[test]
    fn sample_accepts_null_absolute_paths_and_factory_ids() {
        let read = |s: &str| sampler_from_json(&with_sample(s)).map(|d| d.preset.sample);
        assert_eq!(read("null").unwrap(), SampleRef::None);
        let text = r#"{"format":"sinte-sampler-preset","version":1,"params":{}}"#;
        assert_eq!(
            sampler_from_json(text).unwrap().preset.sample,
            SampleRef::None
        );
        let path = absolute("a.wav");
        let json = serde_json::to_string(&path).unwrap();
        assert_eq!(
            read(&format!(r#"{{"path":{json}}}"#)).unwrap(),
            SampleRef::Path(path)
        );
        for id in ["sine", "pluck", "pad", "bass"] {
            let sample = read(&format!(r#"{{"factory":"{id}"}}"#)).unwrap();
            assert_eq!(
                sample,
                SampleRef::Factory(FactorySample::from_id(id).unwrap())
            );
        }
    }

    #[test]
    fn browser_samples_roundtrip_by_name() {
        let mut preset = SamplerPreset::defaults("Web");
        preset.sample = SampleRef::Browser("voz grabada.wav".to_owned());
        let back = sampler_from_json(&sampler_to_json(&preset)).unwrap().preset;
        assert_eq!(back.sample, preset.sample);
        let read = |s: &str| sampler_from_json(&with_sample(s)).map(|d| d.preset.sample);
        assert_eq!(
            read(r#"{"browser":"kick.wav"}"#).unwrap(),
            SampleRef::Browser("kick.wav".to_owned())
        );
    }

    #[test]
    fn browser_names_with_folders_or_control_characters_are_invalid() {
        let long = serde_json::to_string(&"a".repeat(MAX_BROWSER_SAMPLE_NAME_BYTES + 1)).unwrap();
        for bad in [
            r#"{"browser":"carpeta/a.wav"}"#.to_owned(),
            r#"{"browser":"c:\\a.wav"}"#.to_owned(),
            r#"{"browser":"a\u0007.wav"}"#.to_owned(),
            r#"{"browser":""}"#.to_owned(),
            r#"{"browser":7}"#.to_owned(),
            format!(r#"{{"browser":{long}}}"#),
        ] {
            assert!(
                matches!(
                    sampler_from_json(&with_sample(&bad)),
                    Err(PresetError::InvalidSample(_))
                ),
                "{bad}"
            );
        }
    }

    #[test]
    fn other_sample_shapes_are_invalid() {
        let long = format!("/{}", "a".repeat(MAX_SAMPLE_PATH_BYTES));
        let long = serde_json::to_string(&absolute(&long[1..])).unwrap();
        let path = serde_json::to_string(&absolute("a.wav")).unwrap();
        for bad in [
            r#"{"path":"relativo/a.wav"}"#.to_owned(),
            r#"{"path":"a.wav"}"#.to_owned(),
            r#"{"path":7}"#.to_owned(),
            format!(r#"{{"path":{long}}}"#),
            r#"{"factory":"drums"}"#.to_owned(),
            r#"{"factory":1}"#.to_owned(),
            format!(r#"{{"path":{path},"factory":"pad"}}"#),
            r#"{"audio":"UklGRg=="}"#.to_owned(),
            "{}".to_owned(),
            r#""pad""#.to_owned(),
            "[]".to_owned(),
        ] {
            assert!(
                matches!(
                    sampler_from_json(&with_sample(&bad)),
                    Err(PresetError::InvalidSample(_))
                ),
                "{bad}"
            );
        }
    }

    #[test]
    fn other_formats_versions_and_broken_files_are_rejected() {
        let other = |format: &str| {
            format!(r#"{{"format":"{format}","version":1,"name":"X","params":{{}}}}"#)
        };
        assert_eq!(
            sampler_from_json(&other("sinte-preset")),
            Err(PresetError::WrongFormat)
        );
        assert_eq!(
            sampler_from_json(&other("sinte-drums-kit")),
            Err(PresetError::WrongFormat)
        );
        let v2 = r#"{"format":"sinte-sampler-preset","version":2,"params":{}}"#;
        assert_eq!(
            sampler_from_json(v2),
            Err(PresetError::UnsupportedVersion(2))
        );
        assert!(matches!(
            sampler_from_json("{\"format\":"),
            Err(PresetError::Json(..))
        ));
        let no_params = r#"{"format":"sinte-sampler-preset","version":1}"#;
        assert_eq!(
            sampler_from_json(no_params),
            Err(PresetError::MissingParams)
        );
        let mut big = sampler_to_json(&sample());
        big.push_str(&" ".repeat(usize::try_from(MAX_PRESET_BYTES).unwrap()));
        assert_eq!(sampler_from_json(&big), Err(PresetError::TooLarge));
    }

    #[test]
    fn missing_keys_default_unknown_keys_warn_and_values_saturate() {
        let text = r#"{"format":"sinte-sampler-preset","version":1,"name":"Viejo",
            "params":{"cutoff":300,"wavetable":7,"volume":"alto","root":300,"crossfade":-4}}"#;
        let decoded = sampler_from_json(text).unwrap();
        let p = &decoded.preset;
        assert_eq!(p.name, "Viejo");
        assert!((p.get(SamplerParamId::Cutoff) - 300.0).abs() < 1e-3);
        let volume = SamplerParamId::Volume.spec();
        assert!((p.get(SamplerParamId::Volume) - volume.default).abs() < 1e-6);
        let root = SamplerParamId::Root.spec();
        assert!((p.get(SamplerParamId::Root) - root.max).abs() < 1e-6);
        let xfade = SamplerParamId::Crossfade.spec();
        assert!((p.get(SamplerParamId::Crossfade) - xfade.min).abs() < 1e-6);
        let start = SamplerParamId::Start.spec();
        assert!((p.get(SamplerParamId::Start) - start.default).abs() < 1e-6);
        assert_eq!(decoded.warnings.len(), 2, "{:?}", decoded.warnings);
    }

    #[test]
    fn apply_and_matches_use_the_store() {
        let store = ParamStoreOf::<SamplerParamId>::new();
        let p = sample();
        assert!(
            !p.matches(
                &SamplerParamId::all()
                    .iter()
                    .map(|id| store.get(*id))
                    .collect::<Vec<_>>()
                    .try_into()
                    .unwrap()
            )
        );
        p.apply(&store);
        let captured = SamplerPreset::from_store("Prueba", &store, p.sample.clone());
        assert_eq!(captured, p);
        assert!(p.matches(&captured.values));
    }
}
