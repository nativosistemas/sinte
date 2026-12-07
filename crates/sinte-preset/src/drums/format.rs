//! Formato de kit `sinte-drums-kit` v1 (`specs/009-sinte-drums/contracts/preset-format.md`):
//!
//! ```json
//! { "format": "sinte-drums-kit", "version": 1, "name": "808 Basic",
//!   "params": { "tempo": 120, "kick_tune": 50 },
//!   "patterns": [["x...x...x...x...", "....x.......x...", …8 filas…]] }
//! ```
//!
//! Cada fila es una pista (orden de `Track::ALL`) con 16 caracteres: `.` apagado, `x` normal,
//! `X` acento. `seq` no forma parte del kit (FR-918).

use crate::PresetError;
use crate::format::{DecodedOf, MAX_PRESET_BYTES, PresetFormat, json_number, to_f32};
use serde_json::{Map, Value};
use sinte_core::ParamTable;
use sinte_core::constants::{DRUM_PATTERNS, DRUM_STEPS, DRUM_TRACKS};
use sinte_core::drums::{
    DrumParamId, DrumParams, DrumShared, PatternIndex, PatternRows, Step, StepIndex,
};

/// Identificador del formato.
pub const DRUM_FORMAT_ID: &str = "sinte-drums-kit";
/// Versión que se escribe y la máxima que se lee.
pub const DRUM_FORMAT_VERSION: u64 = 1;
/// Tolerancia relativa al comparar valores (detección de «modificado»).
const MATCH_TOLERANCE: f32 = 1e-5;

/// Un kit: sonido, mezcla, ajustes del secuenciador y los 16 patrones.
#[derive(Debug, Clone, PartialEq)]
pub struct DrumKit {
    /// Nombre visible.
    pub name: String,
    /// Parámetros saneados (el valor de `seq` no se usa).
    pub params: DrumParams,
    /// Patrones, 8 filas de 2 bits por paso.
    pub patterns: [PatternRows; DRUM_PATTERNS],
}

impl DrumKit {
    /// Kit vacío con los valores por defecto.
    pub fn defaults(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            params: DrumParams::default(),
            patterns: [[0; DRUM_TRACKS]; DRUM_PATTERNS],
        }
    }

    /// Captura el estado del panel.
    pub fn from_shared(name: impl Into<String>, shared: &DrumShared) -> Self {
        let mut params = DrumParams::default();
        for id in DrumParamId::ALL {
            params.set(id, shared.params.get(id));
        }
        let mut patterns = [[0; DRUM_TRACKS]; DRUM_PATTERNS];
        for (slot, pattern) in patterns.iter_mut().zip(PatternIndex::all()) {
            *slot = shared.bank.pattern(pattern);
        }
        Self {
            name: name.into(),
            params,
            patterns,
        }
    }

    /// Aplica el kit al panel (todo menos SEQ). El audio lo recoge en el bloque siguiente.
    pub fn apply(&self, shared: &DrumShared) {
        for id in DrumParamId::ALL.into_iter().filter(|id| id.in_preset()) {
            // Valores ya saneados: `set` solo podría rechazar uno no finito.
            let _ = shared.params.set(id, self.params.get(id));
        }
        for (rows, pattern) in self.patterns.iter().zip(PatternIndex::all()) {
            shared.bank.set_pattern(pattern, *rows);
        }
    }

    /// `true` si el panel coincide con el kit (sin contar SEQ).
    pub fn matches(&self, shared: &DrumShared) -> bool {
        let params_match = DrumParamId::ALL
            .into_iter()
            .filter(|id| id.in_preset())
            .all(|id| {
                let (a, b) = (self.params.get(id), shared.params.get(id));
                (a - b).abs() <= MATCH_TOLERANCE * a.abs().max(1.0)
            });
        params_match
            && self
                .patterns
                .iter()
                .zip(PatternIndex::all())
                .all(|(rows, p)| *rows == shared.bank.pattern(p))
    }
}

/// Formato de los kits para [`crate::PresetLibraryOf`].
#[derive(Debug, Clone, Copy, Default)]
pub struct DrumKitFormat;

impl PresetFormat for DrumKitFormat {
    type Preset = DrumKit;

    fn name(kit: &DrumKit) -> &str {
        &kit.name
    }

    fn set_name(kit: &mut DrumKit, name: String) {
        kit.name = name;
    }

    fn to_json(kit: &DrumKit) -> String {
        kit_to_json(kit)
    }

    fn from_json(text: &str) -> Result<DecodedOf<DrumKit>, PresetError> {
        kit_from_json(text)
    }
}

fn step_char(step: Step) -> char {
    match step {
        Step::Off => '.',
        Step::Normal => 'x',
        Step::Accent => 'X',
    }
}

fn row_text(row: u32) -> String {
    StepIndex::all()
        .map(|s| step_char(sinte_core::drums::pattern::step_in_row(row, s)))
        .collect()
}

/// Fila de 16 caracteres `.xX` → 2 bits por paso; `None` si no es válida.
pub fn parse_row(text: &str) -> Option<u32> {
    if text.chars().count() != DRUM_STEPS {
        return None;
    }
    text.chars()
        .zip(StepIndex::all())
        .try_fold(0, |row, (c, s)| {
            let step = match c {
                '.' => Step::Off,
                'x' => Step::Normal,
                'X' => Step::Accent,
                _ => return None,
            };
            Some(sinte_core::drums::pattern::with_step(row, s, step))
        })
}

/// Serializa un kit (JSON legible, claves ordenadas, sin patrones vacíos al final).
pub fn kit_to_json(kit: &DrumKit) -> String {
    let params: Map<String, Value> = DrumParamId::ALL
        .into_iter()
        .filter(|id| id.in_preset())
        .map(|id| (id.key().to_owned(), json_number(kit.params.get(id))))
        .collect();
    let used = kit
        .patterns
        .iter()
        .rposition(|rows| rows.iter().any(|r| *r != 0))
        .map_or(1, |last| last + 1);
    let patterns: Vec<Value> = kit
        .patterns
        .iter()
        .take(used)
        .map(|rows| Value::Array(rows.iter().map(|r| Value::from(row_text(*r))).collect()))
        .collect();
    let mut root = Map::new();
    root.insert("format".into(), Value::from(DRUM_FORMAT_ID));
    root.insert("version".into(), Value::from(DRUM_FORMAT_VERSION));
    root.insert("name".into(), Value::from(kit.name.as_str()));
    root.insert("params".into(), Value::Object(params));
    root.insert("patterns".into(), Value::Array(patterns));
    let mut text = serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default();
    text.push('\n');
    text
}

fn parse_patterns(value: Option<&Value>) -> Result<[PatternRows; DRUM_PATTERNS], PresetError> {
    let mut patterns = [[0; DRUM_TRACKS]; DRUM_PATTERNS];
    let Some(value) = value else {
        return Ok(patterns);
    };
    let list = value.as_array().ok_or(PresetError::WrongFormat)?;
    if list.len() > DRUM_PATTERNS {
        return Err(PresetError::WrongFormat);
    }
    for (slot, pattern) in patterns.iter_mut().zip(list) {
        let rows = pattern.as_array().ok_or(PresetError::WrongFormat)?;
        if rows.len() != DRUM_TRACKS {
            return Err(PresetError::WrongFormat);
        }
        for (dst, row) in slot.iter_mut().zip(rows) {
            *dst = row
                .as_str()
                .and_then(parse_row)
                .ok_or(PresetError::WrongFormat)?;
        }
    }
    Ok(patterns)
}

/// Lee un kit.
///
/// # Errors
/// [`PresetError::TooLarge`], [`PresetError::Json`], [`PresetError::WrongFormat`] (otro formato,
/// incluido un preset de Sinte, o patrones mal formados), [`PresetError::UnsupportedVersion`]
/// o [`PresetError::MissingParams`].
pub fn kit_from_json(text: &str) -> Result<DecodedOf<DrumKit>, PresetError> {
    if u64::try_from(text.len()).unwrap_or(u64::MAX) > MAX_PRESET_BYTES {
        return Err(PresetError::TooLarge);
    }
    let root: Value =
        serde_json::from_str(text).map_err(|e| PresetError::Json(e.line(), e.column()))?;
    if root.get("format").and_then(Value::as_str) != Some(DRUM_FORMAT_ID) {
        return Err(PresetError::WrongFormat);
    }
    let version = root
        .get("version")
        .and_then(Value::as_u64)
        .ok_or(PresetError::WrongFormat)?;
    if version == 0 || version > DRUM_FORMAT_VERSION {
        return Err(PresetError::UnsupportedVersion(version));
    }
    let params = root
        .get("params")
        .and_then(Value::as_object)
        .ok_or(PresetError::MissingParams)?;
    let name = root.get("name").and_then(Value::as_str).unwrap_or_default();
    let mut kit = DrumKit::defaults(name);
    kit.patterns = parse_patterns(root.get("patterns"))?;
    let mut warnings = Vec::new();
    for (key, value) in params {
        let Some(id) = DrumParamId::from_key(key).filter(|id| id.in_preset()) else {
            warnings.push(format!("parámetro desconocido «{key}» ignorado"));
            continue;
        };
        match value.as_f64() {
            Some(number) => kit.params.set(id, to_f32(number)),
            None => warnings.push(format!(
                "«{key}» no es un número: se usa el valor por defecto"
            )),
        }
    }
    Ok(DecodedOf {
        preset: kit,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::drums::Track;

    fn sample() -> DrumKit {
        let mut kit = DrumKit::defaults("Prueba");
        kit.params.set(DrumParamId::Tempo, 97.5);
        kit.params.set(DrumParamId::KickTune, 61.3);
        kit.params.set(DrumParamId::Swing, 0.61);
        let mut row = 0;
        for (i, s) in StepIndex::all().enumerate() {
            let step = [Step::Off, Step::Normal, Step::Accent][i % 3];
            row = sinte_core::drums::pattern::with_step(row, s, step);
        }
        kit.patterns[0][Track::Kick.index()] = row;
        kit.patterns[5][Track::Rim.index()] = row;
        kit
    }

    #[test]
    fn round_trip_is_exact() {
        let kit = sample();
        let decoded = kit_from_json(&kit_to_json(&kit)).unwrap();
        assert_eq!(decoded.preset, kit);
        assert_eq!(decoded.warnings, Vec::<String>::new());
    }

    #[test]
    fn output_is_readable_and_has_no_seq() {
        let text = kit_to_json(&sample());
        assert!(text.contains("\"format\": \"sinte-drums-kit\""));
        assert!(text.contains(".xX.xX.xX.xX.xX."));
        assert!(!text.contains("\"seq\""));
    }

    #[test]
    fn seq_and_unknown_keys_warn_and_missing_keys_take_defaults() {
        let text = r#"{"format":"sinte-drums-kit","version":1,"name":"a",
            "params":{"seq":1,"bogus":3,"tempo":"rápido","swing":0.6}}"#;
        let decoded = kit_from_json(text).unwrap();
        assert_eq!(decoded.warnings.len(), 3);
        let kit = decoded.preset;
        assert!((kit.params.get(DrumParamId::Swing) - 0.6).abs() < 1e-6);
        assert!((kit.params.get(DrumParamId::Tempo) - 120.0).abs() < 1e-6);
        assert!(kit.patterns.iter().all(|p| p.iter().all(|r| *r == 0)));
    }

    #[test]
    fn out_of_range_values_saturate() {
        let text = r#"{"format":"sinte-drums-kit","version":1,"params":{"tempo":9999}}"#;
        let kit = kit_from_json(text).unwrap().preset;
        assert!((kit.params.get(DrumParamId::Tempo) - 300.0).abs() < 1e-6);
    }

    #[test]
    fn rejects_foreign_broken_or_malformed_kits() {
        let base = |patterns: &str| {
            format!(
                r#"{{"format":"sinte-drums-kit","version":1,"params":{{}},"patterns":{patterns}}}"#
            )
        };
        let row = "\"................\"";
        let eight = [row; 8].join(",");
        let seven = [row; 7].join(",");
        let seventeen = vec![format!("[{eight}]"); 17].join(",");
        let cases = [
            r#"{"format":"sinte-preset","version":1,"params":{}}"#.to_owned(),
            r#"{"format":"sinte-drums-kit","version":2,"params":{}}"#.to_owned(),
            r#"{"format":"sinte-drums-kit","version":1}"#.to_owned(),
            "{".to_owned(),
            base(&format!("[[{seven}]]")),
            base(&format!(
                "[[{}]]",
                eight.replacen("................", "...............", 1)
            )),
            base(&format!(
                "[[{}]]",
                eight.replacen("................", "...o............", 1)
            )),
            base(&format!("[{seventeen}]")),
            "x".repeat(70_000),
        ];
        for case in &cases {
            assert!(
                kit_from_json(case).is_err(),
                "debe rechazar: {}",
                &case[..case.len().min(80)]
            );
        }
        assert!(kit_from_json(&base(&format!("[[{eight}]]"))).is_ok());
    }

    #[test]
    fn shared_round_trip_and_modified_detection() {
        let shared = DrumShared::new(std::sync::Arc::new(sinte_core::EngineMetrics::new()));
        let kit = sample();
        kit.apply(&shared);
        assert!(kit.matches(&shared));
        assert_eq!(
            DrumKit::from_shared("Prueba", &shared).patterns,
            kit.patterns
        );
        shared.params.set(DrumParamId::Seq, 1.0).unwrap();
        assert!(kit.matches(&shared), "SEQ no cuenta");
        let p0 = PatternIndex::new(0).unwrap();
        shared
            .bank
            .set_step(p0, Track::Clap, StepIndex::new(3).unwrap(), Step::Normal);
        assert!(!kit.matches(&shared), "un paso cambiado cuenta");
    }
}
