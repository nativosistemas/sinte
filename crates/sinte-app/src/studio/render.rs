//! Exportación offline determinista de un proyecto (Historia 7, FR-1062/FR-1063): el mismo motor
//! que en vivo, sin metrónomo y con semilla fija, desde el compás 1 hasta el final del último clip
//! más la cola.

use super::cli::StudioRenderArgs;
use crate::render::{RenderError, RenderSummary, open_output, total_frames, validate_output};
use sinte_core::constants::{STUDIO_RENDER_SEED, TICKS_PER_BEAT};
use sinte_core::drums::sequencer::frames_until_ceil;
use sinte_core::studio::time::frames_per_beat;
use sinte_core::studio::{StudioEngine, StudioShared, compile, song_channel};
use sinte_core::{EngineMetrics, Instrument, ParamSource, SampleRate, StereoFrame};
use sinte_preset::sampler::loader::{LoadOrigin, SampleLoader};
use sinte_preset::studio::Project;
use sinte_preset::studio::library::load_path;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// Duración máxima de la canción exportada (30 min), en segundos.
pub const MAX_SONG_SECONDS: f64 = 1_800.0;
/// Cola por defecto tras el último clip, en segundos.
pub const DEFAULT_TAIL_SECONDS: f32 = 2.0;
/// Frames por bloque de render: los mismos que el procesador en vivo, para que la automatización
/// (que se aplica una vez por bloque, spec 011) suene igual al exportar.
const RENDER_BLOCK_FRAMES: usize = sinte_audio::PROCESS_BLOCK_FRAMES;

/// Exportación validada.
#[derive(Debug, Clone)]
pub struct StudioRenderRequest {
    /// Proyecto.
    pub project: Project,
    /// Frecuencia de muestreo.
    pub sample_rate: SampleRate,
    /// Frames de la canción (hasta el final del último clip).
    pub song_frames: u64,
    /// Frames de cola.
    pub tail_frames: u64,
    /// Ruta de salida.
    pub output: PathBuf,
    /// Sobrescribir si existe.
    pub force: bool,
}

/// Frames que dura la canción del proyecto a su tempo.
pub fn song_frames(project: &Project, sample_rate: SampleRate) -> u64 {
    let ticks = project.arrangement.end_tick();
    // ≤ 2²¹ ticks: exacto en `f64`.
    #[allow(clippy::cast_precision_loss)]
    let beats = ticks as f64 / TICKS_PER_BEAT as f64;
    frames_until_ceil(beats, frames_per_beat(project.tempo, sample_rate))
}

impl StudioRenderRequest {
    /// Valida una exportación de `project`.
    ///
    /// # Errors
    /// [`RenderError::EmptySong`], [`RenderError::SongTooLong`], [`RenderError::Tail`] o los de
    /// la ruta de salida.
    pub fn new(
        project: Project,
        sample_rate: SampleRate,
        tail_seconds: f32,
        output: PathBuf,
        force: bool,
    ) -> Result<Self, RenderError> {
        if project.arrangement.is_empty() {
            return Err(RenderError::EmptySong);
        }
        if !(0.0..=crate::render::MAX_TAIL_SECONDS).contains(&tail_seconds) {
            return Err(RenderError::Tail);
        }
        let frames = song_frames(&project, sample_rate);
        // Frames ≤ 2⁴⁰: la división en `f64` es exacta de sobra para el mensaje.
        #[allow(clippy::cast_precision_loss)]
        let seconds = frames as f64 / sample_rate.as_f64();
        if seconds > MAX_SONG_SECONDS {
            return Err(RenderError::SongTooLong(seconds));
        }
        validate_output(&output, force)?;
        Ok(Self {
            project,
            sample_rate,
            song_frames: frames,
            tail_frames: total_frames(tail_seconds, sample_rate),
            output,
            force,
        })
    }

    /// Valida los argumentos de `render` (lee el proyecto).
    ///
    /// # Errors
    /// Los de [`StudioRenderRequest::new`], la frecuencia o el proyecto.
    pub fn from_args(args: &StudioRenderArgs) -> Result<Self, RenderError> {
        let sample_rate = SampleRate::for_render(args.sample_rate)?;
        let project = load_path(&args.project)?;
        Self::new(
            project,
            sample_rate,
            args.tail,
            args.output.clone(),
            args.force,
        )
    }

    /// Carga con `load_now` el sample de cada pista SAMPLER y se lo da a su ranura. Un sample
    /// que falla deja la pista en silencio con el aviso `sample_missing`/`sample_rejected` (el
    /// render sigue: FR-1463).
    fn load_samples(&self, engine: &mut StudioEngine) {
        for (track, sample) in self.project.sample_refs() {
            let loader = SampleLoader::detached();
            if loader.load_now(sample, LoadOrigin::Project).is_err() {
                tracing::warn!(event = "studio_sample_silenced", track = track.number());
            }
            let (buffer, id) = loader.current_sample();
            engine.set_sample_immediate(track, buffer, id);
        }
    }

    /// Renderiza la canción y entrega los frames en bloques a `sink`. Devuelve los frames.
    ///
    /// # Errors
    /// El primer error de `sink`.
    pub fn render_frames<E>(
        &self,
        mut sink: impl FnMut(&[StereoFrame]) -> Result<(), E>,
    ) -> Result<u64, E> {
        let shared = Arc::new(StudioShared::new(Arc::new(EngineMetrics::new())));
        let arrangement = self.project.apply(&shared);
        let (mut songs, receiver) = song_channel();
        // Cola recién creada: siempre hay hueco.
        let _ = songs.send(compile(&arrangement));
        let mut engine = StudioEngine::new(
            self.sample_rate,
            STUDIO_RENDER_SEED,
            Arc::clone(&shared),
            receiver,
            None,
        );
        engine.set_metronome_enabled(false);
        engine.set_params_immediate(&shared.snapshot());
        self.load_samples(&mut engine);
        shared.request_play(true);
        let total = self.song_frames.saturating_add(self.tail_frames);
        let mut block = [StereoFrame::SILENCE; RENDER_BLOCK_FRAMES];
        let mut written = 0;
        while written < total {
            let len = usize::try_from(total - written)
                .unwrap_or(usize::MAX)
                .min(RENDER_BLOCK_FRAMES);
            let piece = block.get_mut(..len).unwrap_or_default();
            engine.set_params(&shared.snapshot());
            engine.render(piece);
            sink(piece)?;
            written += u64::try_from(len).unwrap_or(0);
        }
        Ok(written)
    }
}

/// Exporta a un WAV estéreo `f32`.
///
/// # Errors
/// [`RenderError::Io`] si falla la escritura; [`RenderError::Exists`] si aparece el archivo.
pub fn render_to_wav(request: &StudioRenderRequest) -> Result<RenderSummary, RenderError> {
    let started = Instant::now();
    tracing::info!(
        event = "studio_export_started",
        output = %request.output.display(),
        frames = request.song_frames + request.tail_frames,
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
    let frames = request.render_frames(|piece| {
        for frame in piece {
            writer.write_sample(frame.l)?;
            writer.write_sample(frame.r)?;
        }
        Ok::<(), hound::Error>(())
    });
    let frames = frames.map_err(io)?;
    writer.finalize().map_err(io)?;
    let summary = RenderSummary {
        frames,
        elapsed_ms: started.elapsed().as_millis(),
    };
    tracing::info!(
        event = "studio_export_finished",
        output = %request.output.display(),
        frames,
        elapsed_ms = summary.elapsed_ms
    );
    Ok(summary)
}

/// Exporta `project` a `output` (sobrescribe): lo usa el botón EXPORT del panel, en un hilo.
///
/// # Errors
/// Cualquier [`RenderError`].
pub fn export_project(project: Project, output: &Path) -> Result<RenderSummary, RenderError> {
    let sample_rate = SampleRate::for_render(48_000)?;
    let request = StudioRenderRequest::new(
        project,
        sample_rate,
        DEFAULT_TAIL_SECONDS,
        output.to_path_buf(),
        true,
    )?;
    render_to_wav(&request)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::Note;
    use sinte_core::constants::TICKS_PER_BAR;
    use sinte_core::studio::{Clip, ClipNote, TrackIndex, TrackKind};
    use sinte_preset::studio::TrackState;

    fn sr() -> SampleRate {
        SampleRate::for_render(48_000).unwrap()
    }

    fn project() -> Project {
        let mut p = Project::empty("Demo");
        p.tracks.push(TrackState::new(TrackKind::Drums));
        p.tracks.push(TrackState::new(TrackKind::Sinte));
        let note = |offset, value| ClipNote {
            offset,
            length: 480,
            note: Note::new(value).unwrap(),
            velocity: 100,
        };
        let drums = TrackIndex::new(0).unwrap();
        let bass = TrackIndex::new(1).unwrap();
        p.arrangement
            .add(Clip::new(drums, 0, TICKS_PER_BAR, vec![note(0, 36), note(1_920, 38)]).unwrap())
            .unwrap();
        p.arrangement
            .add(Clip::new(bass, TICKS_PER_BAR, TICKS_PER_BAR, vec![note(0, 36)]).unwrap())
            .unwrap();
        p
    }

    fn request(p: Project) -> StudioRenderRequest {
        let out = std::env::temp_dir().join("sinte-studio-unit-never-written.wav");
        StudioRenderRequest::new(p, sr(), 0.5, out, true).unwrap()
    }

    fn collect(r: &StudioRenderRequest) -> Vec<StereoFrame> {
        let mut all = Vec::new();
        r.render_frames(|piece| {
            all.extend_from_slice(piece);
            Ok::<(), ()>(())
        })
        .unwrap();
        all
    }

    #[test]
    fn length_is_song_plus_tail() {
        let r = request(project());
        assert_eq!(r.song_frames, 2 * 4 * 24_000);
        assert_eq!(r.tail_frames, 24_000);
        assert_eq!(collect(&r).len(), 8 * 24_000 + 24_000);
    }

    #[test]
    fn render_is_deterministic_and_audible() {
        let a = collect(&request(project()));
        let b = collect(&request(project()));
        assert_eq!(a, b);
        assert!(a.iter().any(|f| f.l.abs() > 0.01));
        assert!(a.iter().all(|f| f.l.abs() <= 1.0 && f.r.abs() <= 1.0));
    }

    #[test]
    fn automation_reaches_the_export() {
        use sinte_core::studio::{AutoPoint, AutoTarget};
        let mut moving = project();
        let silence = [AutoPoint {
            tick: 0,
            value: 0.0,
        }];
        moving
            .arrangement
            .write_automation(TrackIndex::new(0).unwrap(), AutoTarget::Volume, &silence)
            .unwrap();
        moving
            .arrangement
            .write_automation(TrackIndex::new(1).unwrap(), AutoTarget::Volume, &silence)
            .unwrap();
        let out = collect(&request(moving));
        assert!(
            out.iter().all(|f| f.l.abs() < 1e-3),
            "VOLUME automatizado a 0 dB… de silencio"
        );
    }

    #[test]
    fn metronome_never_reaches_the_export() {
        let mut quiet = project();
        quiet.metronome = true;
        assert_eq!(collect(&request(quiet)), collect(&request(project())));
    }

    #[test]
    fn empty_and_too_long_songs_are_rejected() {
        let out = std::env::temp_dir().join("x.wav");
        let empty = StudioRenderRequest::new(Project::empty("x"), sr(), 1.0, out.clone(), true);
        assert!(matches!(empty, Err(RenderError::EmptySong)));
        let mut long = project();
        long.tempo = 40.0;
        let last = TrackIndex::new(0).unwrap();
        long.arrangement
            .add(Clip::new(last, 500 * TICKS_PER_BAR, TICKS_PER_BAR, vec![]).unwrap())
            .unwrap();
        let result = StudioRenderRequest::new(long, sr(), 1.0, out.clone(), true);
        assert!(matches!(result, Err(RenderError::SongTooLong(_))));
        let tail = StudioRenderRequest::new(project(), sr(), 31.0, out, true);
        assert!(matches!(tail, Err(RenderError::Tail)));
    }
}
