//! Render offline determinista de `sinte-drums` (Historia 4, `contracts/cli.md`): el
//! secuenciador arranca en el frame 0, suena `bars` compases y después solo quedan las colas.

use super::cli::DrumRenderArgs;
use crate::render::{
    MAX_RENDER_SECONDS, RenderError, RenderSummary, open_output, total_frames, validate_output,
};
use sinte_core::constants::DRUM_STEPS;
use sinte_core::drums::sequencer::{frames_per_step, frames_until};
use sinte_core::drums::{DrumMachine, DrumParamId, DrumShared, PatternIndex};
use sinte_core::{EngineMetrics, Instrument, ParamSource, SampleRate, StereoFrame};
use sinte_preset::drums::{DrumKit, drum_factory, drum_library};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// Semilla fija del render: mismo comando ⇒ mismos bytes (SC-903).
const RENDER_SEED: u64 = 1;
/// Frames por bloque de render.
const RENDER_BLOCK_FRAMES: usize = 512;

/// Petición de render validada.
#[derive(Debug, Clone)]
pub struct DrumRenderRequest {
    /// Kit (sonido y patrones).
    pub kit: DrumKit,
    /// Patrón que suena.
    pub pattern: PatternIndex,
    /// Compases.
    pub bars: u32,
    /// Tempo en BPM.
    pub tempo: f32,
    /// Swing (0,5–0,75).
    pub swing: f32,
    /// Frames de los compases.
    pub bar_frames: u64,
    /// Frames de cola.
    pub tail_frames: u64,
    /// Frecuencia de muestreo.
    pub sample_rate: SampleRate,
    /// Ruta de salida.
    pub output: PathBuf,
    /// Sobrescribir si existe.
    pub force: bool,
}

/// Resuelve `--preset`: una ruta `.json`, o un kit de usuario o, si no existe ahí, de fábrica.
///
/// # Errors
/// [`RenderError::Preset`] si no existe o no es un kit válido.
pub fn resolve_kit(reference: &str) -> Result<DrumKit, RenderError> {
    let error = |e| RenderError::Preset(reference.to_owned(), e);
    let path = Path::new(reference);
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
    {
        return sinte_preset::load_path_as::<sinte_preset::drums::DrumKitFormat>(path)
            .map(|d| d.preset)
            .map_err(error);
    }
    if let Some(library) = sinte_preset::default_dir().map(|dir| drum_library(&dir))
        && library.exists(reference)
    {
        return library.load(reference).map(|d| d.preset).map_err(error);
    }
    drum_factory(reference).ok_or_else(|| error(sinte_preset::PresetError::NotFound))
}

impl DrumRenderRequest {
    /// Valida los argumentos de la CLI.
    ///
    /// # Errors
    /// [`RenderError`] de uso si algún argumento es inválido.
    pub fn from_args(args: &DrumRenderArgs) -> Result<Self, RenderError> {
        let sample_rate = SampleRate::for_render(args.sample_rate)?;
        if !(args.tail.is_finite() && (0.0..=crate::render::MAX_TAIL_SECONDS).contains(&args.tail))
        {
            return Err(RenderError::Tail);
        }
        validate_output(&args.output, args.force)?;
        let kit = match &args.preset {
            Some(reference) => resolve_kit(reference)?,
            None => drum_factory("Init").unwrap_or_else(|| DrumKit::defaults("Init")),
        };
        let tempo = args
            .tempo
            .unwrap_or_else(|| kit.params.get(DrumParamId::Tempo));
        let swing = args
            .swing
            .unwrap_or_else(|| kit.params.get(DrumParamId::Swing));
        let pattern = args.pattern.map_or_else(
            || PatternIndex::from_number(kit.params.get(DrumParamId::Pattern) + 1.0),
            |n| PatternIndex::from_number(f32::from(n)),
        );
        let step = frames_per_step(tempo, sample_rate);
        let steps = f64::from(args.bars) * f64::from(u32::try_from(DRUM_STEPS).unwrap_or(16));
        let seconds = steps * step / sample_rate.as_f64();
        if seconds > f64::from(MAX_RENDER_SECONDS) {
            return Err(RenderError::Bars(seconds));
        }
        Ok(Self {
            kit,
            pattern,
            bars: args.bars,
            tempo,
            swing,
            bar_frames: frames_until(steps, step),
            tail_frames: if args.tail > 0.0 {
                total_frames(args.tail, sample_rate)
            } else {
                0
            },
            sample_rate,
            output: args.output.clone(),
            force: args.force,
        })
    }

    /// Motor listo para sonar desde el frame 0.
    fn machine(&self) -> (Arc<DrumShared>, DrumMachine) {
        let shared = Arc::new(DrumShared::new(Arc::new(EngineMetrics::new())));
        self.kit.apply(&shared);
        let set = |id, value| {
            // Valores ya validados en la frontera.
            let _ = shared.params.set(id, value);
        };
        set(DrumParamId::Seq, 1.0);
        set(DrumParamId::Tempo, self.tempo);
        set(DrumParamId::Swing, self.swing);
        #[allow(clippy::cast_precision_loss)]
        set(DrumParamId::Pattern, self.pattern.get() as f32);
        let mut machine = DrumMachine::new(self.sample_rate, RENDER_SEED, Arc::clone(&shared));
        machine.set_params_immediate(&shared.snapshot());
        shared.request_play(true);
        (shared, machine)
    }

    /// Todas las muestras del render (para tests y para escribir el WAV).
    pub fn render_frames(&self, mut sink: impl FnMut(&[StereoFrame])) -> u64 {
        let (shared, mut machine) = self.machine();
        let mut block = [StereoFrame::SILENCE; RENDER_BLOCK_FRAMES];
        let mut written = 0u64;
        for (end, playing) in [
            (self.bar_frames, true),
            (self.bar_frames + self.tail_frames, false),
        ] {
            shared.request_play(playing);
            while written < end {
                let len = usize::try_from(end - written)
                    .unwrap_or(usize::MAX)
                    .min(RENDER_BLOCK_FRAMES);
                let chunk = block.get_mut(..len).unwrap_or_default();
                machine.render(chunk);
                sink(chunk);
                written += u64::try_from(len).unwrap_or(0);
            }
        }
        written
    }
}

/// Renderiza la petición a un WAV estéreo `f32`.
///
/// # Errors
/// [`RenderError::Io`] si falla la escritura; [`RenderError::Exists`] si aparece el archivo.
pub fn render_to_wav(request: &DrumRenderRequest) -> Result<RenderSummary, RenderError> {
    let started = Instant::now();
    #[allow(clippy::cast_precision_loss)]
    let seconds = (request.bar_frames + request.tail_frames) as f64 / request.sample_rate.as_f64();
    tracing::info!(
        event = "render_started",
        kit = %request.kit.name,
        pattern = request.pattern.number(),
        bars = request.bars,
        tempo = request.tempo,
        swing = request.swing,
        seconds,
        sample_rate = request.sample_rate.hz(),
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
    let mut failure = None;
    let frames = request.render_frames(|chunk| {
        for frame in chunk {
            if failure.is_none()
                && let Err(e) = writer
                    .write_sample(frame.l)
                    .and_then(|()| writer.write_sample(frame.r))
            {
                failure = Some(e);
            }
        }
    });
    if let Some(e) = failure {
        return Err(io(e));
    }
    writer.finalize().map_err(io)?;
    let summary = RenderSummary {
        frames,
        elapsed_ms: started.elapsed().as_millis(),
    };
    tracing::info!(event = "render_finished", frames = summary.frames, elapsed_ms = summary.elapsed_ms, output = %request.output.display());
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn request(extra: &[&str]) -> Result<DrumRenderRequest, RenderError> {
        #[derive(Parser)]
        struct Wrapper {
            #[command(flatten)]
            args: DrumRenderArgs,
        }
        let dir = std::env::temp_dir().join("sinte-drums-render-test.wav");
        let mut argv = vec!["test", dir.to_str().unwrap_or("x.wav"), "--force"];
        argv.extend_from_slice(extra);
        let wrapper = Wrapper::try_parse_from(argv).map_err(|_| RenderError::Tail)?;
        DrumRenderRequest::from_args(&wrapper.args)
    }

    #[test]
    fn bars_and_tail_set_the_length() {
        let r = request(&["--preset", "808 Basic", "--bars", "4", "--tail", "1"]).unwrap();
        assert_eq!(r.bar_frames, 4 * 16 * 6_000);
        assert_eq!(r.tail_frames, 48_000);
    }

    #[test]
    fn overrides_replace_the_kit_values() {
        let r = request(&[
            "--preset",
            "House",
            "--tempo",
            "100",
            "--swing",
            "60",
            "--pattern",
            "2",
        ])
        .unwrap();
        assert!((r.tempo - 100.0).abs() < 1e-6 && (r.swing - 0.6).abs() < 1e-6);
        assert_eq!(r.pattern.number(), 2);
    }

    #[test]
    fn too_many_bars_is_a_usage_error() {
        let error = request(&["--bars", "100", "--tempo", "40"]).unwrap_err();
        assert!(matches!(error, RenderError::Bars(_)) && error.is_usage());
        assert!(error.to_string().contains("el máximo es 60 s"));
    }

    #[test]
    fn unknown_or_foreign_presets_are_rejected() {
        assert!(matches!(
            request(&["--preset", "No existe"]),
            Err(RenderError::Preset(..))
        ));
    }

    #[test]
    fn same_request_same_samples() {
        let r = request(&["--preset", "Electro", "--bars", "1"]).unwrap();
        let collect = || {
            let mut all = Vec::new();
            r.render_frames(|chunk| all.extend_from_slice(chunk));
            all
        };
        let first = collect();
        assert!(first.iter().any(|f| f.l.abs() > 0.01));
        assert_eq!(first, collect());
    }
}
