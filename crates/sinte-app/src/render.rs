//! Render offline determinista a WAV (US3). Solo depende de `sinte-core` y `hound`.

use crate::cli::RenderArgs;
use sinte_core::constants::DECLICK_RELEASE_MS;
use sinte_core::{
    Engine, Note, NoteEvent, OscillatorParams, ParamError, ParamId, ParamSource, ParamStore,
    SampleRate, SampleRateError, StereoFrame,
};
use std::fs::{File, OpenOptions};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::Instant;
use thiserror::Error;

/// Duración máxima de un render en segundos.
pub const MAX_RENDER_SECONDS: f32 = 60.0;
/// Cola máxima tras soltar la nota (`--tail`), en segundos.
pub const MAX_TAIL_SECONDS: f32 = 30.0;
/// Frames por bloque de render.
const RENDER_BLOCK_FRAMES: usize = 512;

/// Error del render.
#[derive(Debug, Error)]
pub enum RenderError {
    /// La ruta no termina en `.wav`.
    #[error("la ruta de salida debe tener extensión .wav")]
    Extension,
    /// El archivo existe y no se pidió `--force`.
    #[error("el archivo de salida ya existe (usa --force para sobrescribirlo)")]
    Exists,
    /// El directorio de salida no existe.
    #[error("el directorio de salida no existe")]
    MissingDirectory,
    /// Nota fuera de 0..=127.
    #[error("nota fuera de rango (0–127)")]
    Note,
    /// Duración fuera de (0, 60].
    #[error("duración fuera de rango (0, {MAX_RENDER_SECONDS}] s")]
    Duration,
    /// Cola fuera de [0, 30].
    #[error("cola fuera de rango [0, {MAX_TAIL_SECONDS}] s")]
    Tail,
    /// Frecuencia de muestreo no soportada.
    #[error(transparent)]
    SampleRate(#[from] SampleRateError),
    /// Parámetro no finito.
    #[error("parámetro {0:?} inválido: {1}")]
    Param(ParamId, ParamError),
    /// No se pudo cargar el preset.
    #[error("preset «{0}»: {1}")]
    Preset(String, sinte_preset::PresetError),
    /// Los compases pedidos superan la duración máxima (spec 009).
    #[error("los compases pedidos duran {0:.1} s; el máximo es {MAX_RENDER_SECONDS} s")]
    Bars(f64),
    /// Proyecto de Sinte Studio inválido o ilegible (spec 010).
    #[error("proyecto: {0}")]
    Project(#[from] sinte_preset::studio::ProjectError),
    /// El proyecto no tiene clips (spec 010).
    #[error("el proyecto no tiene clips: no hay nada que exportar")]
    EmptySong,
    /// La canción supera la duración máxima de exportación (spec 010).
    #[error("la canción dura {0:.1} s; el máximo es {max} s", max = crate::studio::render::MAX_SONG_SECONDS)]
    SongTooLong(f64),
    /// El sample no se pudo cargar (spec 014): el mensaje es el de `SampleError`.
    #[error(transparent)]
    Sample(#[from] sinte_core::sampler::SampleError),
    /// No hay sample que renderizar (spec 014).
    #[error("el preset «{0}» no tiene sample; usa --sample")]
    NoSample(String),
    /// Partitura de Sinte Voz ilegible o con una letra que no se puede cantar (spec 022).
    #[error(transparent)]
    Score(#[from] sinte_preset::singer::ScoreError),
    /// El banco de voz no se puede usar (spec 023): el mensaje es el de `BankError`.
    #[error("banco de voz: {0}")]
    Bank(sinte_preset::singer::bank::BankError),
    /// Error de E/S o de codificación WAV.
    #[error("no se pudo escribir el WAV: {0}")]
    Io(String),
}

impl RenderError {
    /// `true` si es un error de uso (código de salida 2).
    pub const fn is_usage(&self) -> bool {
        match self {
            // Carpeta inexistente: uso inválido; banco rechazado: error de ejecución.
            Self::Bank(e) => matches!(e, sinte_preset::singer::bank::BankError::NotFound),
            Self::Io(_) | Self::Sample(_) | Self::Score(_) => false,
            _ => true,
        }
    }
}

/// Petición de render validada (tipos de dominio: no puede representar estados inválidos).
#[derive(Debug, Clone)]
pub struct RenderRequest {
    /// Nota.
    pub note: Note,
    /// Frames con la nota (se suelta justo antes del final de este tramo).
    pub frames: u64,
    /// Frames extra tras la nota (colas de los efectos).
    pub tail_frames: u64,
    /// Frecuencia de muestreo.
    pub sample_rate: SampleRate,
    /// Parámetros del oscilador.
    pub params: OscillatorParams,
    /// Semilla.
    pub seed: u64,
    /// Ruta de salida.
    pub output: PathBuf,
    /// Sobrescribir si existe.
    pub force: bool,
}

impl RenderRequest {
    /// Valida los argumentos de la CLI.
    ///
    /// # Errors
    /// [`RenderError`] de uso si algún argumento es inválido.
    pub fn from_args(args: &RenderArgs) -> Result<Self, RenderError> {
        let note = Note::new(args.note).ok_or(RenderError::Note)?;
        let sample_rate = SampleRate::for_render(args.sample_rate)?;
        if !(args.seconds.is_finite() && args.seconds > 0.0 && args.seconds <= MAX_RENDER_SECONDS) {
            return Err(RenderError::Duration);
        }
        if !(args.tail.is_finite() && (0.0..=MAX_TAIL_SECONDS).contains(&args.tail)) {
            return Err(RenderError::Tail);
        }
        validate_output(&args.output, args.force)?;
        let tail_frames = if args.tail > 0.0 {
            total_frames(args.tail, sample_rate)
        } else {
            0
        };
        Ok(Self {
            note,
            frames: total_frames(args.seconds, sample_rate),
            tail_frames,
            sample_rate,
            params: params_from(args)?,
            seed: args.seed,
            output: args.output.clone(),
            force: args.force,
        })
    }
}

fn params_from(args: &RenderArgs) -> Result<OscillatorParams, RenderError> {
    if let Some(reference) = &args.preset {
        let store = ParamStore::new();
        resolve_preset(reference)
            .map_err(|e| RenderError::Preset(reference.clone(), e))?
            .apply(&store);
        return Ok(store.snapshot());
    }
    let store = ParamStore::new();
    let waveform: sinte_core::Waveform = args.waveform.into();
    let filter_type: sinte_core::FilterType = args.filter.into();
    let lfo_wave: sinte_core::LfoWave = args.lfo_wave.into();
    let values = [
        (ParamId::Waveform, f32::from(waveform.index())),
        (ParamId::Invert, if args.invert { 1.0 } else { 0.0 }),
        (ParamId::Coarse, f32::from(args.coarse)),
        (ParamId::Fine, args.fine),
        (ParamId::Detune, args.detune),
        (ParamId::PhaseOffset, args.phase_offset),
        (ParamId::StereoPhase, args.stereo_phase),
        (ParamId::PhaseRand, args.phase_rand),
        (ParamId::Pan, args.pan),
        (ParamId::Volume, args.volume),
        (ParamId::FilterType, f32::from(filter_type.index())),
        (ParamId::Cutoff, args.cutoff),
        (ParamId::Resonance, args.resonance),
        (ParamId::FilterEnvAmount, args.filter_env_amount),
        (ParamId::KeyTrack, args.key_track),
        (ParamId::LfoWave, f32::from(lfo_wave.index())),
        (ParamId::LfoRate, args.lfo_rate),
        (ParamId::LfoPitch, args.vibrato),
        (ParamId::LfoAmp, args.tremolo),
        (ParamId::LfoFilter, args.lfo_filter),
        (ParamId::DelayTime, args.delay_time),
        (ParamId::DelayFeedback, args.delay_feedback),
        (ParamId::DelayMix, args.delay_mix),
        (ParamId::ReverbSize, args.reverb_size),
        (ParamId::ReverbDamp, args.reverb_damp),
        (ParamId::ReverbMix, args.reverb_mix),
        (ParamId::SubLevel, args.sub),
        (ParamId::PulseWidth, args.pw),
        (ParamId::PluckTone, args.pluck_tone),
        (ParamId::LfoPwm, args.lfo_pwm),
        (
            ParamId::ChorusMode,
            f32::from(sinte_core::ChorusMode::from(args.chorus).index()),
        ),
    ];
    for (id, value) in values {
        store
            .set(id, value)
            .map_err(|e| RenderError::Param(id, e))?;
    }
    Ok(store.snapshot())
}

/// Resuelve `--preset`: una ruta `.json`, o un nombre de la biblioteca de usuario o, si no
/// existe ahí, de fábrica.
///
/// # Errors
/// [`sinte_preset::PresetError`] si el preset no existe o no se puede leer.
pub fn resolve_preset(reference: &str) -> Result<sinte_preset::Preset, sinte_preset::PresetError> {
    let path = Path::new(reference);
    let is_path = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        || reference.contains(['/', '\\']);
    if is_path {
        return sinte_preset::load_path(path).map(|d| d.preset);
    }
    let user = sinte_preset::default_dir()
        .map(sinte_preset::PresetLibrary::new)
        .filter(|library| library.exists(reference));
    match user {
        Some(library) => library.load(reference).map(|d| d.preset),
        None => sinte_preset::factory(reference).ok_or(sinte_preset::PresetError::NotFound),
    }
}

pub(crate) fn validate_output(path: &Path, force: bool) -> Result<(), RenderError> {
    let is_wav = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("wav"));
    if !is_wav {
        return Err(RenderError::Extension);
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !parent.is_dir() {
        return Err(RenderError::MissingDirectory);
    }
    if !force && path.exists() {
        return Err(RenderError::Exists);
    }
    Ok(())
}

/// Número de frames de `seconds` segundos (redondeado).
pub fn total_frames(seconds: f32, sample_rate: SampleRate) -> u64 {
    let frames = (f64::from(seconds) * sample_rate.as_f64()).round();
    // seconds ∈ (0, 60] y sample_rate ≤ 96 kHz ⇒ frames ≤ 5,76 M: cabe en u64.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = frames as u64;
    frames
}

/// Frame en el que se suelta la nota para que el archivo termine en silencio.
pub fn release_frame(frames: u64, sample_rate: SampleRate) -> u64 {
    frames.saturating_sub(u64::from(sample_rate.samples_for_ms(DECLICK_RELEASE_MS)))
}

/// Resumen del render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderSummary {
    /// Frames escritos.
    pub frames: u64,
    /// Milisegundos de cómputo.
    pub elapsed_ms: u128,
}

pub(crate) fn open_output(path: &Path, force: bool) -> Result<File, RenderError> {
    let mut options = OpenOptions::new();
    options.write(true);
    if force {
        options.create(true).truncate(true);
    } else {
        // `create_new` es atómico: evita la carrera TOCTOU entre la comprobación y la creación.
        options.create_new(true);
    }
    options.open(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => RenderError::Exists,
        _ => RenderError::Io(e.kind().to_string()),
    })
}

/// Renderiza la petición a un WAV estéreo `f32`.
///
/// # Errors
/// [`RenderError::Io`] si falla la escritura; [`RenderError::Exists`] si aparece el archivo.
pub fn render_to_wav(request: &RenderRequest) -> Result<RenderSummary, RenderError> {
    let started = Instant::now();
    tracing::info!(
        event = "render_started",
        note = request.note.value(),
        frames = request.frames,
        sample_rate = request.sample_rate.hz(),
        waveform = request.params.waveform.label(),
        output = %request.output.display(),
    );
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: request.sample_rate.hz(),
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let file = BufWriter::new(open_output(&request.output, request.force)?);
    let io = |e: hound::Error| RenderError::Io(e.to_string());
    let mut writer = hound::WavWriter::new(file, spec).map_err(io)?;
    let mut engine = Engine::new(request.sample_rate, request.seed);
    engine.set_params_immediate(&request.params);
    engine.handle_event(NoteEvent::note_on(request.note, 100));
    let release_at = release_frame(request.frames, request.sample_rate);
    let mut block = [StereoFrame::SILENCE; RENDER_BLOCK_FRAMES];
    let mut written: u64 = 0;
    let total = request.frames.saturating_add(request.tail_frames);
    while written < total {
        let remaining = usize::try_from(total - written).unwrap_or(usize::MAX);
        let len = remaining.min(RENDER_BLOCK_FRAMES);
        for frame in block.iter_mut().take(len) {
            if written == release_at {
                engine.handle_event(NoteEvent::NoteOff { note: request.note });
            }
            *frame = engine.next_frame();
            written += 1;
        }
        for frame in block.iter().take(len) {
            writer.write_sample(frame.l).map_err(io)?;
            writer.write_sample(frame.r).map_err(io)?;
        }
    }
    writer.finalize().map_err(io)?;
    let summary = RenderSummary {
        frames: written,
        elapsed_ms: started.elapsed().as_millis(),
    };
    tracing::info!(event = "render_finished", frames = summary.frames, elapsed_ms = summary.elapsed_ms, output = %request.output.display());
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap()
    }

    #[test]
    fn frame_math() {
        assert_eq!(total_frames(1.0, sr()), 48_000);
        assert_eq!(total_frames(0.5, sr()), 24_000);
        assert_eq!(release_frame(48_000, sr()), 48_000 - 1_440);
        assert_eq!(release_frame(100, sr()), 0);
    }

    #[test]
    fn output_validation() {
        let dir = std::env::temp_dir();
        assert!(matches!(
            validate_output(Path::new("x.mp3"), false),
            Err(RenderError::Extension)
        ));
        assert!(matches!(
            validate_output(Path::new("/no/existe/x.wav"), false),
            Err(RenderError::MissingDirectory)
        ));
        assert!(validate_output(&dir.join("sinte-unit-nonexistent.WAV"), false).is_ok());
    }

    #[test]
    fn usage_classification() {
        assert!(RenderError::Exists.is_usage());
        assert!(!RenderError::Io("x".into()).is_usage());
    }
}
