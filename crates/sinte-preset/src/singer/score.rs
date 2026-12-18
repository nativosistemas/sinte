//! Partitura `sinte-voz-score` v1 (spec 022) y v2 (spec 023: `engine` y `bank`,
//! contracts/file-formats.md): tempo, sonido, letra y notas. Se valida como entrada no confiable (Principio III) y se canta convirtiéndola en un
//! proyecto de una pista VOZ (research R10).

use super::format::{BankRef, SingerPreset, apply_params, params_object};
use crate::format::{MAX_PRESET_BYTES, json_number, to_f32};
use crate::studio::{Project, Sound, TrackState};
use serde_json::{Map, Value};
use sinte_core::Note;
use sinte_core::constants::{
    MAX_SCORE_NOTES, MAX_TEMPO_BPM, MIN_TEMPO_BPM, STUDIO_MAX_TICKS, TICKS_PER_BAR, TICKS_PER_BEAT,
};
use sinte_core::singer::{Dialect, EngineChoice, Lyric, LyricError, SingerParamId, analyze};
use sinte_core::studio::{Arrangement, Clip, ClipNote, TrackIndex, TrackKind};
use thiserror::Error;

/// Identificador del formato.
pub const SCORE_FORMAT_ID: &str = "sinte-voz-score";
/// Versión que se escribe y la máxima que se lee.
pub const SCORE_FORMAT_VERSION: u64 = 2;
/// Tempo por defecto.
pub const DEFAULT_SCORE_TEMPO: f32 = 120.0;
/// Velocidad por defecto de una nota.
pub const DEFAULT_SCORE_VELOCITY: u8 = 100;

/// Error de una partitura (en español, sin rutas).
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ScoreError {
    /// Más de 64 KiB.
    #[error("la partitura es demasiado grande (máximo 64 KiB)")]
    TooLarge,
    /// JSON mal formado.
    #[error("la partitura no es JSON válido (línea {0}, columna {1})")]
    Json(usize, usize),
    /// No es una partitura de Sinte Voz.
    #[error("el archivo no es una partitura de Sinte Voz")]
    WrongFormat,
    /// Versión más nueva.
    #[error("versión de partitura {0} no soportada (actualiza Sinte)")]
    UnsupportedVersion(u64),
    /// Contenido inválido.
    #[error("partitura inválida: {0}")]
    Invalid(String),
    /// La letra no se puede cantar.
    #[error(transparent)]
    Lyric(#[from] LyricError),
}

/// Sonido de la partitura.
#[derive(Debug, Clone, PartialEq)]
pub enum ScoreSound {
    /// Preset por nombre (usuario o fábrica).
    Preset(String),
    /// Parámetros sobre Init.
    Params(SingerPreset),
}

/// Nota de la partitura, en ticks (960 por negra).
pub type ScoreNote = ClipNote;

/// Partitura validada.
#[derive(Debug, Clone, PartialEq)]
pub struct Score {
    /// Nombre.
    pub name: String,
    /// Tempo (BPM).
    pub tempo: f32,
    /// Sonido.
    pub sound: ScoreSound,
    /// Dialecto que reemplaza el del sonido.
    pub dialect: Option<Dialect>,
    /// Letra.
    pub lyric: Lyric,
    /// Notas (1–2048).
    pub notes: Vec<ScoreNote>,
    /// Motor que reemplaza el del sonido (v2).
    pub engine: Option<EngineChoice>,
    /// Banco que reemplaza el del sonido (v2; rutas relativas a la partitura).
    pub bank: Option<BankRef>,
}

fn invalid(what: impl Into<String>) -> ScoreError {
    ScoreError::Invalid(what.into())
}

/// Negras → ticks, redondeando (`None` si no es finito, es negativo o pasa del máximo).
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

/// Ticks → negras.
fn ticks_to_beats(ticks: u64) -> f64 {
    // < 2²¹: exacto en f64.
    #[allow(clippy::cast_precision_loss)]
    let beats = ticks as f64 / TICKS_PER_BEAT as f64;
    beats
}

fn parse_note(value: &Value, index: usize) -> Result<ScoreNote, ScoreError> {
    let what = |why: &str| invalid(format!("la nota {index}: {why}"));
    let object = value
        .as_object()
        .ok_or_else(|| what("debe ser un objeto"))?;
    let note = object
        .get("note")
        .and_then(Value::as_u64)
        .and_then(|n| u8::try_from(n).ok())
        .and_then(Note::new)
        .ok_or_else(|| what("«note» debe ser un entero 0–127"))?;
    let velocity = match object.get("velocity") {
        None | Some(Value::Null) => DEFAULT_SCORE_VELOCITY,
        Some(v) => v
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .filter(|v| (1..=127).contains(v))
            .ok_or_else(|| what("«velocity» debe ser un entero 1–127"))?,
    };
    let beats = |key: &str| {
        object
            .get(key)
            .and_then(Value::as_f64)
            .ok_or_else(|| what(&format!("falta «{key}» (en negras)")))
    };
    let length = beats("length")?;
    if length.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return Err(what("«length» debe ser mayor que 0"));
    }
    let far = || what("pasa del final máximo de una canción");
    let offset = beats_to_ticks(beats("start")?).ok_or_else(far)?;
    let length = beats_to_ticks(length).ok_or_else(far)?.max(1);
    if offset.saturating_add(length) > STUDIO_MAX_TICKS {
        return Err(far());
    }
    Ok(ClipNote {
        offset,
        length,
        note,
        velocity,
    })
}

fn parse_sound(
    value: Option<&Value>,
    warnings: &mut Vec<String>,
) -> Result<ScoreSound, ScoreError> {
    let Some(value) = value else {
        return Ok(ScoreSound::Preset("Init".into()));
    };
    let object = value
        .as_object()
        .ok_or_else(|| invalid("«sound» debe ser un objeto"))?;
    if let Some(name) = object.get("preset") {
        let name = name
            .as_str()
            .ok_or_else(|| invalid("«sound.preset» debe ser texto"))?;
        return Ok(ScoreSound::Preset(name.to_owned()));
    }
    if let Some(params) = object.get("params") {
        let params = params
            .as_object()
            .ok_or_else(|| invalid("«sound.params» debe ser un objeto"))?;
        let mut preset = SingerPreset::defaults("");
        warnings.extend(apply_params(&mut preset, params));
        return Ok(ScoreSound::Params(preset));
    }
    Err(invalid("«sound» necesita «preset» o «params»"))
}

/// Partitura leída con sus avisos.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedScore {
    /// Partitura.
    pub score: Score,
    /// Avisos (parámetros saturados o desconocidos, tempo fuera de rango).
    pub warnings: Vec<String>,
}

impl Score {
    /// Lee y valida una partitura.
    ///
    /// # Errors
    /// Cualquier [`ScoreError`].
    #[allow(clippy::too_many_lines)] // validación campo a campo, lineal
    pub fn from_json(text: &str) -> Result<DecodedScore, ScoreError> {
        if u64::try_from(text.len()).unwrap_or(u64::MAX) > MAX_PRESET_BYTES {
            return Err(ScoreError::TooLarge);
        }
        let root: Value =
            serde_json::from_str(text).map_err(|e| ScoreError::Json(e.line(), e.column()))?;
        if root.get("format").and_then(Value::as_str) != Some(SCORE_FORMAT_ID) {
            return Err(ScoreError::WrongFormat);
        }
        let version = root
            .get("version")
            .and_then(Value::as_u64)
            .ok_or(ScoreError::WrongFormat)?;
        if version == 0 || version > SCORE_FORMAT_VERSION {
            return Err(ScoreError::UnsupportedVersion(version));
        }
        let mut warnings = Vec::new();
        let tempo = match root.get("tempo") {
            None => DEFAULT_SCORE_TEMPO,
            Some(v) => {
                let t = v
                    .as_f64()
                    .map(to_f32)
                    .filter(|t| t.is_finite())
                    .ok_or_else(|| invalid("«tempo» debe ser un número"))?;
                if !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&t) {
                    warnings.push(format!("tempo {t} fuera de 40–300: se satura"));
                }
                t.clamp(MIN_TEMPO_BPM, MAX_TEMPO_BPM)
            }
        };
        let dialect = match root.get("dialect") {
            None | Some(Value::Null) => None,
            Some(v) => Some(
                v.as_str()
                    .and_then(Dialect::from_key)
                    .ok_or_else(|| invalid("«dialect» debe ser «neutro» o «rioplatense»"))?,
            ),
        };
        let lyric = Lyric::parse(
            root.get("lyric")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("falta «lyric»"))?,
        )?;
        analyze(&lyric)?;
        let notes = root
            .get("notes")
            .and_then(Value::as_array)
            .ok_or_else(|| invalid("falta la lista «notes»"))?;
        if notes.is_empty() || notes.len() > MAX_SCORE_NOTES {
            return Err(invalid(format!(
                "«notes» debe tener de 1 a {MAX_SCORE_NOTES} notas"
            )));
        }
        let notes = notes
            .iter()
            .enumerate()
            .map(|(i, n)| parse_note(n, i + 1))
            .collect::<Result<Vec<_>, _>>()?;
        let sound = parse_sound(root.get("sound"), &mut warnings)?;
        let engine = match root.get("engine") {
            None | Some(Value::Null) => None,
            Some(v) => Some(
                v.as_str()
                    .and_then(|k| EngineChoice::from_key(k.trim()))
                    .ok_or_else(|| invalid("«engine» debe ser «formantes» o «banco»"))?,
            ),
        };
        let bank = root
            .get("bank")
            .filter(|b| !b.is_null())
            .and_then(|b| BankRef::from_value(b, &mut warnings));
        let score = Self {
            name: root
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            tempo,
            sound,
            dialect,
            lyric,
            notes,
            engine,
            bank,
        };
        Ok(DecodedScore { score, warnings })
    }

    /// Serializa (JSON legible).
    pub fn to_json(&self) -> String {
        let mut root = Map::new();
        root.insert("format".into(), Value::from(SCORE_FORMAT_ID));
        let v2 = self.engine.is_some() || self.bank.is_some();
        root.insert(
            "version".into(),
            Value::from(if v2 { SCORE_FORMAT_VERSION } else { 1 }),
        );
        root.insert("name".into(), Value::from(self.name.as_str()));
        root.insert("tempo".into(), json_number(self.tempo));
        let mut sound = Map::new();
        match &self.sound {
            ScoreSound::Preset(name) => {
                sound.insert("preset".into(), Value::from(name.as_str()));
            }
            ScoreSound::Params(preset) => {
                sound.insert("params".into(), Value::Object(params_object(preset)));
            }
        }
        root.insert("sound".into(), Value::Object(sound));
        if let Some(dialect) = self.dialect {
            root.insert("dialect".into(), Value::from(dialect.key()));
        }
        if let Some(engine) = self.engine {
            root.insert("engine".into(), Value::from(engine.key()));
        }
        if let Some(bank) = &self.bank {
            root.insert("bank".into(), bank.to_value());
        }
        root.insert("lyric".into(), Value::from(self.lyric.as_str()));
        let notes = self
            .notes
            .iter()
            .map(|n| {
                let mut m = Map::new();
                m.insert("note".into(), Value::from(n.note.value()));
                m.insert("start".into(), Value::from(ticks_to_beats(n.offset)));
                m.insert("length".into(), Value::from(ticks_to_beats(n.length)));
                m.insert("velocity".into(), Value::from(n.velocity));
                Value::Object(m)
            })
            .collect();
        root.insert("notes".into(), Value::Array(notes));
        let mut text = serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default();
        text.push('\n');
        text
    }

    /// Proyecto de una pista VOZ con un clip desde el compás 1 que lleva las notas y la letra.
    /// `sound` es el preset ya resuelto (el de la partitura o el que eligió quien llama); el
    /// dialecto de la partitura lo reemplaza.
    ///
    /// # Errors
    /// [`ScoreError::Invalid`] si las notas no caben en un clip.
    pub fn to_project(&self, sound: &SingerPreset) -> Result<Project, ScoreError> {
        let mut preset = sound.clone();
        if let Some(dialect) = self.dialect {
            preset.set(SingerParamId::Dialect, f32::from(dialect.index()));
        }
        if let Some(engine) = self.engine {
            preset.set(
                SingerParamId::Engine,
                if engine == EngineChoice::Bank {
                    1.0
                } else {
                    0.0
                },
            );
        }
        if let Some(bank) = &self.bank {
            preset.bank = Some(bank.clone());
        }
        let end = self.notes.iter().map(ClipNote::end).max().unwrap_or(0);
        let length = end.div_ceil(TICKS_PER_BAR).max(1) * TICKS_PER_BAR;
        let clip = Clip::new(TrackIndex::default(), 0, length, self.notes.clone())
            .map_err(|e| invalid(e.to_string()))?
            .with_lyric(Some(self.lyric.clone()));
        let mut arrangement = Arrangement::new();
        arrangement.add(clip).map_err(|e| invalid(e.to_string()))?;
        let mut project = Project::empty(self.name.clone());
        project.tempo = self.tempo;
        let mut track = TrackState::new(TrackKind::Singer);
        track.sound = Sound::Singer(preset);
        project.tracks.push(track);
        project.arrangement = arrangement;
        Ok(project)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CIELITO: &str = r#"{
      "format": "sinte-voz-score", "version": 1, "name": "Cielito lindo", "tempo": 96,
      "sound": { "preset": "Tenor" }, "dialect": "rioplatense",
      "lyric": "De la Sie-rra Mo-re-na",
      "notes": [
        { "note": 67, "start": 0, "length": 0.5 },
        { "note": 72, "start": 0.5, "length": 1, "velocity": 110 }
      ]
    }"#;

    #[test]
    fn reads_the_contract_example() {
        let d = Score::from_json(CIELITO).unwrap();
        assert_eq!(d.warnings, Vec::<String>::new());
        let s = d.score;
        assert!((s.tempo - 96.0).abs() < f32::EPSILON);
        assert_eq!(s.sound, ScoreSound::Preset("Tenor".into()));
        assert_eq!(s.dialect, Some(Dialect::Rioplatense));
        assert_eq!(s.notes.len(), 2);
        assert_eq!(
            (s.notes[1].offset, s.notes[1].length, s.notes[1].velocity),
            (480, 960, 110)
        );
        assert_eq!(s.notes[0].velocity, 100);
    }

    #[test]
    fn round_trip() {
        let s = Score::from_json(CIELITO).unwrap().score;
        assert_eq!(Score::from_json(&s.to_json()).unwrap().score, s);
    }

    #[test]
    fn invalid_scores_are_rejected() {
        let with = |field: &str, value: &str| {
            let mut v: Value = serde_json::from_str(CIELITO).unwrap();
            v[field] = serde_json::from_str(value).unwrap();
            Score::from_json(&v.to_string())
        };
        assert!(matches!(with("notes", "[]"), Err(ScoreError::Invalid(_))));
        assert!(matches!(
            with("lyric", "\"\""),
            Err(ScoreError::Lyric(LyricError::Empty))
        ));
        assert!(matches!(
            with("lyric", "\"sol_es\""),
            Err(ScoreError::Lyric(_))
        ));
        assert!(matches!(
            with("tempo", "\"rápido\""),
            Err(ScoreError::Invalid(_))
        ));
        assert!(matches!(
            with("dialect", "\"porteño\""),
            Err(ScoreError::Invalid(_))
        ));
        assert!(matches!(
            with("notes", r#"[{"note":60,"start":0,"length":0}]"#),
            Err(ScoreError::Invalid(_))
        ));
        assert!(matches!(
            with("notes", r#"[{"note":60,"start":-1,"length":1}]"#),
            Err(ScoreError::Invalid(_))
        ));
        assert_eq!(with("version", "3"), Err(ScoreError::UnsupportedVersion(3)));
        assert_eq!(
            Score::from_json(&"x".repeat(70_000)),
            Err(ScoreError::TooLarge)
        );
        let many: Vec<String> = (0..=MAX_SCORE_NOTES)
            .map(|i| format!(r#"{{"note":60,"start":{i},"length":0.5}}"#))
            .collect();
        assert!(with("notes", &format!("[{}]", many.join(","))).is_err());
    }

    #[test]
    fn out_of_range_tempo_is_clamped_with_a_warning() {
        let text = CIELITO.replace("\"tempo\": 96", "\"tempo\": 900");
        let d = Score::from_json(&text).unwrap();
        assert!((d.score.tempo - MAX_TEMPO_BPM).abs() < f32::EPSILON);
        assert_eq!(d.warnings.len(), 1);
    }

    #[test]
    fn becomes_a_one_track_project() {
        let s = Score::from_json(CIELITO).unwrap().score;
        let project = s.to_project(&SingerPreset::defaults("Tenor")).unwrap();
        assert_eq!(project.tracks.len(), 1);
        assert_eq!(project.tracks[0].sound.kind(), TrackKind::Singer);
        let clip = &project.arrangement.clips()[0];
        assert_eq!(clip.length(), TICKS_PER_BAR);
        assert_eq!(
            clip.lyric().map(Lyric::as_str),
            Some("De la Sie-rra Mo-re-na")
        );
        if let Sound::Singer(p) = &project.tracks[0].sound {
            assert!((p.get(SingerParamId::Dialect) - 1.0).abs() < f32::EPSILON);
        }
        let back = Project::from_json(&project.to_json()).unwrap();
        assert_eq!(back.arrangement, project.arrangement);
    }
}
