//! Formato de proyecto `sinte-studio-project` v1 (`contracts/project-format.md`, research R5).
//!
//! El sonido de cada pista es el JSON de su preset (`sinte-preset`, `sinte-drums-kit` o, desde
//! la spec 014, `sinte-sampler-preset` con la ruta de su sample) incrustado tal cual; las notas van como arrays `[offset, length, note, velocity]`. Al leer se
//! valida todo y cualquier violación rechaza el archivo entero (FR-1060).

use crate::PresetError;
use crate::drums::{DrumKit, kit_from_json, kit_to_json};
use crate::format::{Preset, json_number, to_f32};
use crate::sampler::loader::SampleRef;
use crate::sampler::{SamplerPreset, sampler_factory, sampler_from_json, sampler_to_json};
use crate::singer::{SingerPreset, singer_factory, singer_from_json, singer_to_json};
use serde_json::{Map, Value};
use sinte_core::Note;
use sinte_core::constants::{STUDIO_MAX_CLIPS, STUDIO_MAX_NOTES, STUDIO_MAX_TRACKS};
use sinte_core::drums::DrumParamId;
use sinte_core::singer::{Lyric, analyze};
use sinte_core::studio::{
    Arrangement, ArrangementError, AutoPoint, AutoTarget, Clip, ClipNote, Lane, StudioParamId,
    StudioShared, TrackIndex, TrackKind,
};
use thiserror::Error;

/// Identificador del formato.
pub const PROJECT_FORMAT_ID: &str = "sinte-studio-project";
/// Versión que se escribe y la máxima que se lee.
pub const PROJECT_FORMAT_VERSION: u64 = 1;
/// Tamaño máximo de un proyecto, en bytes (4 MiB).
pub const MAX_PROJECT_BYTES: u64 = 4 * 1024 * 1024;

/// Error de proyecto. Los mensajes no incluyen rutas (Principio III).
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ProjectError {
    /// Archivo mayor que el límite.
    #[error("el proyecto es demasiado grande (máximo 4 MiB)")]
    TooLarge,
    /// JSON mal formado (línea, columna).
    #[error("el proyecto no es JSON válido (línea {0}, columna {1})")]
    Json(usize, usize),
    /// No es un proyecto de Sinte Studio.
    #[error("el archivo no es un proyecto de Sinte Studio")]
    WrongFormat,
    /// Versión más nueva que la soportada.
    #[error("versión de proyecto {0} no soportada (actualiza Sinte)")]
    UnsupportedVersion(u64),
    /// Contenido inválido (campo y motivo).
    #[error("proyecto inválido: {0}")]
    Invalid(String),
    /// Sonido de una pista inválido.
    #[error("sonido de la pista {0} inválido: {1}")]
    Sound(usize, PresetError),
    /// Nombre no válido, proyecto inexistente o E/S.
    #[error(transparent)]
    Library(#[from] PresetError),
}

fn invalid(what: impl Into<String>) -> ProjectError {
    ProjectError::Invalid(what.into())
}

/// Sonido de una pista.
// Como mucho 8 valores vivos y fuera del audio: no compensa la indirección de un `Box`.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Sound {
    /// Preset de Sinte.
    Sinte(Preset),
    /// Kit de Sinte Drums y su interruptor SEQ.
    Drums {
        /// Kit (sonido, mezcla, tempo propio y patrones).
        kit: DrumKit,
        /// SEQ: el secuenciador sigue al transporte del estudio.
        seq: bool,
    },
    /// Preset de Sinte Sampler (parámetros y referencia del sample, nunca el audio).
    Sampler(SamplerPreset),
    /// Preset de Sinte Voz (spec 022; la letra va en cada clip, nunca en el preset).
    Singer(SingerPreset),
}

impl Sound {
    /// Sonido por defecto de un tipo de pista.
    pub fn default_for(kind: TrackKind) -> Self {
        match kind {
            TrackKind::Sinte => Self::Sinte(Preset::defaults("Init")),
            TrackKind::Drums => Self::Drums {
                kit: DrumKit::defaults("Init"),
                seq: false,
            },
            // «Init» de fábrica: una pista nueva suena con el seno incrustado.
            TrackKind::Sampler => Self::Sampler(
                sampler_factory("Init").unwrap_or_else(|| SamplerPreset::defaults("Init")),
            ),
            TrackKind::Singer => Self::Singer(
                singer_factory("Init").unwrap_or_else(|| SingerPreset::defaults("Init")),
            ),
        }
    }

    /// Tipo de pista del sonido.
    pub const fn kind(&self) -> TrackKind {
        match self {
            Self::Sinte(_) => TrackKind::Sinte,
            Self::Drums { .. } => TrackKind::Drums,
            Self::Sampler(_) => TrackKind::Sampler,
            Self::Singer(_) => TrackKind::Singer,
        }
    }
}

/// Una pista guardada.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackState {
    /// VOLUME (lineal, 0–2).
    pub volume: f32,
    /// PAN (−1–1).
    pub pan: f32,
    /// MUTE.
    pub mute: bool,
    /// SOLO.
    pub solo: bool,
    /// Sonido (y, con él, el tipo).
    pub sound: Sound,
}

impl TrackState {
    /// Pista nueva con la mezcla y el sonido por defecto.
    pub fn new(kind: TrackKind) -> Self {
        let volume = StudioParamId::volume(TrackIndex::default()).spec().default;
        Self {
            volume,
            pan: 0.0,
            mute: false,
            solo: false,
            sound: Sound::default_for(kind),
        }
    }
}

/// Proyecto completo.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    /// Nombre visible.
    pub name: String,
    /// TEMPO (BPM).
    pub tempo: f32,
    /// METRO.
    pub metronome: bool,
    /// VOLUME del MASTER.
    pub master_volume: f32,
    /// Pistas, en orden (la pista `i` va a la ranura `i`).
    pub tracks: Vec<TrackState>,
    /// Clips (sus pistas son índices de `tracks`).
    pub arrangement: Arrangement,
}

fn default_of(id: StudioParamId) -> f32 {
    id.spec().default
}

fn sanitize(id: StudioParamId, value: f32) -> f32 {
    let spec = id.spec();
    spec.sanitize(value).unwrap_or(spec.default)
}

impl Project {
    /// Proyecto vacío con los valores por defecto.
    pub fn empty(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            tempo: default_of(StudioParamId::TEMPO),
            metronome: false,
            master_volume: default_of(StudioParamId::MASTER_VOLUME),
            tracks: Vec::new(),
            arrangement: Arrangement::new(),
        }
    }

    /// Captura el estado del estudio. Las pistas se compactan en orden de ranura y los clips se
    /// renumeran en consecuencia. Las pistas SAMPLER se guardan sin sample (ver
    /// [`Project::capture_with`]).
    pub fn capture(
        name: impl Into<String>,
        shared: &StudioShared,
        arrangement: &Arrangement,
    ) -> Self {
        Self::capture_with(name, shared, arrangement, |_| SampleRef::None)
    }

    /// Como [`Project::capture`], con la referencia del sample de cada pista SAMPLER (la sabe
    /// su `SampleLoader`, no el estado compartido).
    pub fn capture_with(
        name: impl Into<String>,
        shared: &StudioShared,
        arrangement: &Arrangement,
        sample_of: impl Fn(TrackIndex) -> SampleRef,
    ) -> Self {
        let params = &shared.params;
        let used: Vec<(TrackIndex, TrackKind)> = shared.tracks().collect();
        let tracks = used
            .iter()
            .map(|(slot, kind)| capture_track(shared, *slot, *kind, &sample_of))
            .collect();
        let mut arrangement = arrangement.clone();
        arrangement.remap_tracks(|t| {
            used.iter()
                .position(|(slot, _)| *slot == t)
                .and_then(TrackIndex::new)
        });
        Self {
            name: name.into(),
            tempo: params.get(StudioParamId::TEMPO),
            metronome: params.get(StudioParamId::METRONOME) >= 0.5,
            master_volume: params.get(StudioParamId::MASTER_VOLUME),
            tracks,
            arrangement,
        }
    }

    /// Pistas SAMPLER y la referencia de su sample (pista `i` → ranura `i`): quien abre el
    /// proyecto las carga con `load_now` antes de arrancar el audio.
    pub fn sample_refs(&self) -> impl Iterator<Item = (TrackIndex, &SampleRef)> {
        self.tracks
            .iter()
            .enumerate()
            .filter_map(|(i, track)| match &track.sound {
                Sound::Sampler(preset) => TrackIndex::new(i).map(|t| (t, &preset.sample)),
                _ => None,
            })
    }

    /// Aplica el proyecto al estudio (pista `i` → ranura `i`; las demás quedan vacías y con la
    /// mezcla por defecto) y devuelve su arreglo.
    pub fn apply(&self, shared: &StudioShared) -> Arrangement {
        let params = &shared.params;
        let _ = params.set(StudioParamId::TEMPO, self.tempo);
        let _ = params.set(
            StudioParamId::METRONOME,
            f32::from(u8::from(self.metronome)),
        );
        let _ = params.set(StudioParamId::MASTER_VOLUME, self.master_volume);
        for slot in TrackIndex::all() {
            if let Some(track) = self.tracks.get(slot.get()) {
                apply_track(shared, slot, track);
            } else {
                shared.slot(slot).set_kind(None);
                for id in mix_ids(slot) {
                    params.reset(id);
                }
            }
        }
        self.arrangement.clone()
    }

    /// Serializa (JSON legible).
    pub fn to_json(&self) -> String {
        let mut root = Map::new();
        root.insert("format".into(), Value::from(PROJECT_FORMAT_ID));
        root.insert("version".into(), Value::from(PROJECT_FORMAT_VERSION));
        root.insert("name".into(), Value::from(self.name.as_str()));
        root.insert("tempo".into(), json_number(self.tempo));
        root.insert("metronome".into(), Value::from(self.metronome));
        root.insert("master_volume".into(), json_number(self.master_volume));
        let tracks = self.tracks.iter().map(track_to_json).collect();
        root.insert("tracks".into(), Value::Array(tracks));
        let clips = self.arrangement.clips().iter().map(clip_to_json).collect();
        root.insert("clips".into(), Value::Array(clips));
        let lanes = self.arrangement.lanes().iter().map(lane_to_json).collect();
        root.insert("automation".into(), Value::Array(lanes));
        let mut text = serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default();
        text.push('\n');
        text
    }

    /// Lee y valida un proyecto.
    ///
    /// # Errors
    /// Cualquier [`ProjectError`] de formato o contenido.
    pub fn from_json(text: &str) -> Result<Self, ProjectError> {
        if u64::try_from(text.len()).unwrap_or(u64::MAX) > MAX_PROJECT_BYTES {
            return Err(ProjectError::TooLarge);
        }
        let root: Value =
            serde_json::from_str(text).map_err(|e| ProjectError::Json(e.line(), e.column()))?;
        if root.get("format").and_then(Value::as_str) != Some(PROJECT_FORMAT_ID) {
            return Err(ProjectError::WrongFormat);
        }
        let version = root
            .get("version")
            .and_then(Value::as_u64)
            .ok_or(ProjectError::WrongFormat)?;
        if version == 0 || version > PROJECT_FORMAT_VERSION {
            return Err(ProjectError::UnsupportedVersion(version));
        }
        let tracks = parse_tracks(&root)?;
        let kinds: Vec<TrackKind> = tracks.iter().map(|t| t.sound.kind()).collect();
        let mut arrangement = parse_clips(&root, &kinds)?;
        parse_automation(&root, &tracks, &mut arrangement)?;
        Ok(Self {
            name: root
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            tempo: sanitize(StudioParamId::TEMPO, number(&root, "tempo")?),
            metronome: flag(&root, "metronome")?,
            master_volume: sanitize(
                StudioParamId::MASTER_VOLUME,
                number(&root, "master_volume")?,
            ),
            tracks,
            arrangement,
        })
    }
}

fn mix_ids(slot: TrackIndex) -> [StudioParamId; 4] {
    [
        StudioParamId::volume(slot),
        StudioParamId::pan(slot),
        StudioParamId::mute(slot),
        StudioParamId::solo(slot),
    ]
}

fn capture_track(
    shared: &StudioShared,
    slot: TrackIndex,
    kind: TrackKind,
    sample_of: &impl Fn(TrackIndex) -> SampleRef,
) -> TrackState {
    let p = &shared.params;
    let state = shared.slot(slot);
    let sound = match kind {
        TrackKind::Sinte => Sound::Sinte(Preset::from_store("", &state.synth)),
        TrackKind::Drums => {
            // SEQ viaja aparte (como en el estado del plugin): el kit lo guarda siempre apagado.
            let mut kit = DrumKit::from_shared("", &state.drums);
            kit.params.set(DrumParamId::Seq, 0.0);
            Sound::Drums {
                kit,
                seq: state.drums.params.get(DrumParamId::Seq) >= 0.5,
            }
        }
        TrackKind::Sampler => Sound::Sampler(SamplerPreset::from_store(
            "",
            &state.sampler.params,
            sample_of(slot),
        )),
        TrackKind::Singer => Sound::Singer(SingerPreset::from_store("", &state.singer.params)),
    };
    TrackState {
        volume: p.get(StudioParamId::volume(slot)),
        pan: p.get(StudioParamId::pan(slot)),
        mute: p.get(StudioParamId::mute(slot)) >= 0.5,
        solo: p.get(StudioParamId::solo(slot)) >= 0.5,
        sound,
    }
}

fn apply_track(shared: &StudioShared, slot: TrackIndex, track: &TrackState) {
    let p = &shared.params;
    let state = shared.slot(slot);
    match &track.sound {
        Sound::Sinte(preset) => preset.apply(&state.synth),
        Sound::Drums { kit, seq } => {
            kit.apply(&state.drums);
            let _ = state
                .drums
                .params
                .set(DrumParamId::Seq, f32::from(u8::from(*seq)));
        }
        Sound::Sampler(preset) => preset.apply(&state.sampler.params),
        Sound::Singer(preset) => preset.apply(&state.singer.params),
    }
    let _ = p.set(StudioParamId::volume(slot), track.volume);
    let _ = p.set(StudioParamId::pan(slot), track.pan);
    let _ = p.set(StudioParamId::mute(slot), f32::from(u8::from(track.mute)));
    let _ = p.set(StudioParamId::solo(slot), f32::from(u8::from(track.solo)));
    state.set_kind(Some(track.sound.kind()));
}

fn track_to_json(track: &TrackState) -> Value {
    let mut map = Map::new();
    map.insert("kind".into(), Value::from(track.sound.kind().key()));
    map.insert("volume".into(), json_number(track.volume));
    map.insert("pan".into(), json_number(track.pan));
    map.insert("mute".into(), Value::from(track.mute));
    map.insert("solo".into(), Value::from(track.solo));
    let sound = match &track.sound {
        Sound::Sinte(preset) => crate::format::to_json(preset),
        Sound::Drums { kit, seq } => {
            map.insert("seq".into(), Value::from(*seq));
            kit_to_json(kit)
        }
        Sound::Sampler(preset) => sampler_to_json(preset),
        Sound::Singer(preset) => singer_to_json(preset),
    };
    let sound = serde_json::from_str(&sound).unwrap_or(Value::Null);
    map.insert("sound".into(), sound);
    Value::Object(map)
}

fn clip_to_json(clip: &Clip) -> Value {
    let notes = clip
        .notes()
        .iter()
        .map(|n| {
            Value::Array(vec![
                Value::from(n.offset),
                Value::from(n.length),
                Value::from(n.note.value()),
                Value::from(n.velocity),
            ])
        })
        .collect();
    let mut map = Map::new();
    map.insert("track".into(), Value::from(clip.track().get()));
    map.insert("start".into(), Value::from(clip.start()));
    map.insert("length".into(), Value::from(clip.length()));
    map.insert("notes".into(), Value::Array(notes));
    if let Some(lyric) = clip.lyric() {
        map.insert("lyric".into(), Value::from(lyric.as_str()));
    }
    Value::Object(map)
}

fn number(object: &Value, key: &str) -> Result<f32, ProjectError> {
    object
        .get(key)
        .and_then(Value::as_f64)
        .map(to_f32)
        .ok_or_else(|| invalid(format!("«{key}» debe ser un número")))
}

fn flag(object: &Value, key: &str) -> Result<bool, ProjectError> {
    object
        .get(key)
        .and_then(Value::as_bool)
        .ok_or_else(|| invalid(format!("«{key}» debe ser true o false")))
}

fn unsigned(value: &Value, what: &str) -> Result<u64, ProjectError> {
    value
        .as_u64()
        .ok_or_else(|| invalid(format!("«{what}» debe ser un entero no negativo")))
}

fn array<'a>(object: &'a Value, key: &str) -> Result<&'a Vec<Value>, ProjectError> {
    object
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| invalid(format!("falta la lista «{key}»")))
}

fn parse_tracks(root: &Value) -> Result<Vec<TrackState>, ProjectError> {
    let tracks = array(root, "tracks")?;
    if tracks.len() > STUDIO_MAX_TRACKS {
        return Err(invalid(format!("más de {STUDIO_MAX_TRACKS} pistas")));
    }
    tracks
        .iter()
        .enumerate()
        .map(|(i, track)| parse_track(i, track))
        .collect()
}

fn parse_track(index: usize, track: &Value) -> Result<TrackState, ProjectError> {
    let kind = track
        .get("kind")
        .and_then(Value::as_str)
        .and_then(TrackKind::from_key)
        .ok_or_else(|| invalid(format!("pista {}: tipo desconocido", index + 1)))?;
    let sound_text = track
        .get("sound")
        .filter(|s| s.is_object())
        .map(Value::to_string)
        .ok_or_else(|| invalid(format!("pista {}: falta «sound»", index + 1)))?;
    let error = |e| ProjectError::Sound(index + 1, e);
    let sound = match kind {
        TrackKind::Sinte => {
            Sound::Sinte(crate::format::from_json(&sound_text).map_err(error)?.preset)
        }
        TrackKind::Drums => Sound::Drums {
            kit: kit_from_json(&sound_text).map_err(error)?.preset,
            seq: track.get("seq").and_then(Value::as_bool).unwrap_or(false),
        },
        TrackKind::Sampler => Sound::Sampler(sampler_from_json(&sound_text).map_err(error)?.preset),
        TrackKind::Singer => Sound::Singer(singer_from_json(&sound_text).map_err(error)?.preset),
    };
    let slot = TrackIndex::default();
    Ok(TrackState {
        volume: sanitize(StudioParamId::volume(slot), number(track, "volume")?),
        pan: sanitize(StudioParamId::pan(slot), number(track, "pan")?),
        mute: flag(track, "mute")?,
        solo: flag(track, "solo")?,
        sound,
    })
}

fn lane_to_json(lane: &Lane) -> Value {
    let points = lane
        .points
        .iter()
        .map(|p| Value::Array(vec![Value::from(p.tick), json_number(p.value)]))
        .collect();
    let mut map = Map::new();
    map.insert("track".into(), Value::from(lane.track.get()));
    map.insert("target".into(), Value::from(lane.target.key()));
    map.insert("points".into(), Value::Array(points));
    Value::Object(map)
}

/// Lee `automation` (spec 011). Opcional: los proyectos de la spec 010 no la tienen.
fn parse_automation(
    root: &Value,
    tracks: &[TrackState],
    arrangement: &mut Arrangement,
) -> Result<(), ProjectError> {
    let Some(lanes) = root.get("automation") else {
        return Ok(());
    };
    let lanes = lanes
        .as_array()
        .ok_or_else(|| invalid("«automation» debe ser una lista"))?;
    for (i, lane) in lanes.iter().enumerate() {
        let lane = parse_lane(lane, tracks)
            .map_err(|why| invalid(format!("automatización {}: {why}", i + 1)))?;
        arrangement.add_lane(&lane).map_err(arrangement_error)?;
    }
    Ok(())
}

fn parse_lane(lane: &Value, tracks: &[TrackState]) -> Result<Lane, String> {
    let index = lane
        .get("track")
        .and_then(Value::as_u64)
        .and_then(|t| usize::try_from(t).ok())
        .ok_or("falta «track»")?;
    let kind = tracks
        .get(index)
        .map(|t| t.sound.kind())
        .ok_or("pista inexistente")?;
    let track = TrackIndex::new(index).ok_or("pista inexistente")?;
    let target = lane
        .get("target")
        .and_then(Value::as_str)
        .and_then(AutoTarget::from_key)
        .filter(|t| t.fits(kind))
        .ok_or("parámetro desconocido para esa pista")?;
    let bad = "cada punto es [tick, valor]";
    let points = lane
        .get("points")
        .and_then(Value::as_array)
        .ok_or(bad)?
        .iter()
        .map(|point| {
            let pair = point.as_array().filter(|p| p.len() == 2).ok_or(bad)?;
            let tick = pair.first().and_then(Value::as_u64).ok_or(bad)?;
            let value = pair.get(1).and_then(Value::as_f64).ok_or(bad)?;
            Ok(AutoPoint {
                tick,
                value: to_f32(value),
            })
        })
        .collect::<Result<Vec<_>, &str>>()?;
    Ok(Lane {
        track,
        target,
        points,
    })
}

fn parse_clips(root: &Value, tracks: &[TrackKind]) -> Result<Arrangement, ProjectError> {
    let clips = array(root, "clips")?;
    if clips.len() > STUDIO_MAX_CLIPS {
        return Err(invalid(format!("más de {STUDIO_MAX_CLIPS} clips")));
    }
    let mut arrangement = Arrangement::new();
    for (i, clip) in clips.iter().enumerate() {
        let clip = parse_clip(clip, tracks).map_err(|e| match e {
            ProjectError::Invalid(why) => invalid(format!("clip {}: {why}", i + 1)),
            other => other,
        })?;
        arrangement.add(clip).map_err(arrangement_error)?;
    }
    Ok(arrangement)
}

fn arrangement_error(error: ArrangementError) -> ProjectError {
    invalid(error.to_string())
}

fn parse_clip(clip: &Value, tracks: &[TrackKind]) -> Result<Clip, ProjectError> {
    let field = |key: &str| {
        clip.get(key)
            .ok_or_else(|| invalid(format!("falta «{key}»")))
            .and_then(|v| unsigned(v, key))
    };
    let track = usize::try_from(field("track")?)
        .ok()
        .filter(|t| *t < tracks.len())
        .and_then(TrackIndex::new)
        .ok_or_else(|| invalid("pista inexistente"))?;
    let lyric = parse_lyric(clip, tracks.get(track.get()).copied())?;
    let notes = array(clip, "notes")?;
    if notes.len() > STUDIO_MAX_NOTES {
        return Err(invalid(format!("más de {STUDIO_MAX_NOTES} notas")));
    }
    let notes = notes
        .iter()
        .map(parse_note)
        .collect::<Result<Vec<_>, _>>()?;
    Clip::new(track, field("start")?, field("length")?, notes)
        .map(|c| c.with_lyric(lyric))
        .map_err(arrangement_error)
}

/// Letra opcional de un clip (spec 022): solo en pistas VOZ, y tiene que poder cantarse.
fn parse_lyric(clip: &Value, kind: Option<TrackKind>) -> Result<Option<Lyric>, ProjectError> {
    let Some(value) = clip.get("lyric") else {
        return Ok(None);
    };
    if kind != Some(TrackKind::Singer) {
        return Err(invalid("tiene letra pero su pista no es VOZ"));
    }
    let text = value
        .as_str()
        .ok_or_else(|| invalid("«lyric» debe ser texto"))?;
    let lyric = Lyric::parse(text).map_err(|e| invalid(e.to_string()))?;
    analyze(&lyric).map_err(|e| invalid(e.to_string()))?;
    Ok(Some(lyric))
}

fn parse_note(note: &Value) -> Result<ClipNote, ProjectError> {
    let bad = || invalid("cada nota es [inicio, duración, nota 0–127, velocidad 1–127]");
    let fields = note.as_array().filter(|f| f.len() == 4).ok_or_else(bad)?;
    let mut values = fields.iter().map(Value::as_u64);
    let mut next = || values.next().flatten().ok_or_else(bad);
    let (offset, length, value, velocity) = (next()?, next()?, next()?, next()?);
    let note = u8::try_from(value)
        .ok()
        .and_then(Note::new)
        .ok_or_else(bad)?;
    let velocity = u8::try_from(velocity)
        .ok()
        .filter(|v| (1..=127).contains(v))
        .ok_or_else(bad)?;
    Ok(ClipNote {
        offset,
        length,
        note,
        velocity,
    })
}

#[cfg(test)]
mod tests;
