//! Render offline determinista de `sinte-sampler` (Historia 6, `contracts/cli.md`): la nota
//! empieza en el frame 0, se suelta en `duration` y después suena la cola hasta
//! `duration + tail`. Mismo sample y mismas opciones ⇒ mismos bytes (SC-1407).

use super::cli::SamplerRenderArgs;
use crate::render::{RenderError, RenderSummary, open_output, total_frames, validate_output};
use sinte_core::sampler::{SampleBuffer, Sampler, SamplerShared};
use sinte_core::{EngineMetrics, Note, NoteEvent, ParamSource, SampleRate, StereoFrame};
use sinte_preset::PresetError;
use sinte_preset::sampler::loader::{LoadOrigin, SampleLoader, SampleRef};
use sinte_preset::sampler::{SamplerFormat, SamplerPreset, sampler_factory, sampler_library};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// Frames por bloque de render.
const RENDER_BLOCK_FRAMES: usize = 512;
/// Preset por defecto.
const DEFAULT_PRESET: &str = "Init";

/// Resuelve `--preset`: una ruta `.json`, o un preset de usuario o, si no existe ahí, de
/// fábrica.
///
/// # Errors
/// [`RenderError::Preset`] si no existe o no es un preset del sampler.
pub fn resolve_preset(reference: &str) -> Result<SamplerPreset, RenderError> {
    let error = |e| RenderError::Preset(reference.to_owned(), e);
    let path = Path::new(reference);
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
    {
        return sinte_preset::load_path_as::<SamplerFormat>(path)
            .map(|d| d.preset)
            .map_err(error);
    }
    if let Some(library) = sinte_preset::default_dir().map(|dir| sampler_library(&dir))
        && library.exists(reference)
    {
        return library.load(reference).map(|d| d.preset).map_err(error);
    }
    sampler_factory(reference).ok_or_else(|| error(PresetError::NotFound))
}

/// Nombre visible de un sample (nunca la ruta completa).
fn sample_name(sample: &SampleRef) -> String {
    match sample {
        SampleRef::None => String::new(),
        SampleRef::Path(path) => sinte_preset::sampler::wav::display_name(Path::new(path)),
        SampleRef::Factory(factory) => factory.file_name().to_owned(),
        SampleRef::Browser(name) => name.clone(),
    }
}

/// Petición de render validada.
#[derive(Debug, Clone)]
pub struct SamplerRenderRequest {
    /// Preset (parámetros y sample que suena: el de `--sample` si se dio).
    pub preset: SamplerPreset,
    /// Nota.
    pub note: Note,
    /// Velocidad (1–127).
    pub velocity: u8,
    /// Frames con la nota pulsada.
    pub note_frames: u64,
    /// Frames de cola.
    pub tail_frames: u64,
    /// Frecuencia de muestreo.
    pub sample_rate: SampleRate,
    /// Ruta de salida.
    pub output: PathBuf,
    /// Sobrescribir si existe.
    pub force: bool,
}

impl SamplerRenderRequest {
    /// Valida los argumentos de la CLI y resuelve el preset (sin leer el sample todavía).
    ///
    /// # Errors
    /// [`RenderError`] de uso si algún argumento es inválido, el preset no existe o no hay
    /// sample.
    pub fn from_args(args: &SamplerRenderArgs) -> Result<Self, RenderError> {
        let note = Note::new(args.note).ok_or(RenderError::Note)?;
        let sample_rate = SampleRate::for_render(args.sample_rate)?;
        if !(args.duration.is_finite()
            && args.duration > 0.0
            && args.duration <= crate::render::MAX_RENDER_SECONDS)
        {
            return Err(RenderError::Duration);
        }
        if !(args.tail.is_finite() && (0.0..=crate::render::MAX_TAIL_SECONDS).contains(&args.tail))
        {
            return Err(RenderError::Tail);
        }
        let mut preset = resolve_preset(args.preset.as_deref().unwrap_or(DEFAULT_PRESET))?;
        if let Some(path) = &args.sample {
            preset.sample = SampleRef::Path(path.to_string_lossy().into_owned());
        }
        if preset.sample == SampleRef::None {
            return Err(RenderError::NoSample(preset.name));
        }
        validate_output(&args.output, args.force)?;
        Ok(Self {
            preset,
            note,
            velocity: args.velocity.clamp(1, 127),
            note_frames: total_frames(args.duration, sample_rate),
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

    /// Carga el sample con `load_now` (origen `Cli`).
    ///
    /// # Errors
    /// [`RenderError::Sample`] si el archivo no se puede usar.
    pub fn load(&self) -> Result<Arc<SampleBuffer>, RenderError> {
        let loader = SampleLoader::detached();
        loader.load_now(&self.preset.sample, LoadOrigin::Cli)?;
        loader
            .current()
            .ok_or_else(|| RenderError::NoSample(self.preset.name.clone()))
    }

    /// Todas las muestras del render sobre `buffer` (para tests y para escribir el WAV).
    pub fn render_frames(
        &self,
        buffer: Arc<SampleBuffer>,
        mut sink: impl FnMut(&[StereoFrame]),
    ) -> u64 {
        let shared = Arc::new(SamplerShared::new(Arc::new(EngineMetrics::new())));
        self.preset.apply(&shared.params);
        let (mut sampler, _link) = Sampler::new(self.sample_rate, Arc::clone(&shared));
        sampler.set_params_immediate(&shared.snapshot());
        sampler.set_sample_immediate(Some(buffer), 1);
        sampler.handle_event(NoteEvent::note_on(self.note, self.velocity));
        let mut block = [StereoFrame::SILENCE; RENDER_BLOCK_FRAMES];
        let mut written = 0_u64;
        let total = self.note_frames + self.tail_frames;
        for end in [self.note_frames, total] {
            while written < end {
                let len = usize::try_from(end - written)
                    .unwrap_or(usize::MAX)
                    .min(RENDER_BLOCK_FRAMES);
                let chunk = block.get_mut(..len).unwrap_or_default();
                sampler.render(chunk);
                sink(chunk);
                written += u64::try_from(len).unwrap_or(0);
            }
            if end == self.note_frames {
                sampler.handle_event(NoteEvent::NoteOff { note: self.note });
            }
        }
        written
    }
}

/// Carga el sample y renderiza la petición a un WAV estéreo `f32`. El sample se carga antes
/// de crear la salida: un sample inválido no deja ningún archivo.
///
/// # Errors
/// [`RenderError::Sample`] si el sample no sirve; [`RenderError::Io`] si falla la escritura.
pub fn render_to_wav(request: &SamplerRenderRequest) -> Result<RenderSummary, RenderError> {
    let started = Instant::now();
    let buffer = request.load()?;
    #[allow(clippy::cast_precision_loss)]
    let seconds = (request.note_frames + request.tail_frames) as f64 / request.sample_rate.as_f64();
    tracing::info!(
        event = "render_started",
        preset = request.preset.name.as_str(),
        sample = %sample_name(&request.preset.sample),
        note = request.note.value(),
        velocity = request.velocity,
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
    let frames = request.render_frames(buffer, |chunk| {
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
    use sinte_core::sampler::Channels;
    use sinte_preset::sampler::FactorySample;

    fn request(extra: &[&str]) -> Result<SamplerRenderRequest, RenderError> {
        #[derive(Parser)]
        struct Wrapper {
            #[command(flatten)]
            args: SamplerRenderArgs,
        }
        let out = std::env::temp_dir().join("sinte-sampler-render-test.wav");
        let mut argv = vec!["test", out.to_str().unwrap_or("x.wav"), "--force"];
        argv.extend_from_slice(extra);
        let wrapper = Wrapper::try_parse_from(argv).map_err(|_| RenderError::Tail)?;
        SamplerRenderRequest::from_args(&wrapper.args)
    }

    fn sine() -> Arc<SampleBuffer> {
        let data: Vec<f32> = (0..4_800_u16)
            .map(|i| (f32::from(i) * 0.05).sin() * 0.5)
            .collect();
        Arc::new(
            SampleBuffer::new(Channels::Mono, 48_000, data.into())
                .unwrap_or_else(|_| unreachable!("sample de prueba válido")),
        )
    }

    #[test]
    fn duration_and_tail_set_the_length() {
        let r = request(&["--sample", "x.wav", "--duration", "0.5", "--tail", "1"]).unwrap();
        assert_eq!((r.note_frames, r.tail_frames), (24_000, 48_000));
        assert_eq!((r.note.value(), r.velocity), (60, 100));
    }

    #[test]
    fn by_default_it_plays_init_with_its_factory_sample() {
        let r = request(&[]).unwrap();
        assert_eq!(r.preset.name, "Init");
        assert_eq!(r.preset.sample, SampleRef::Factory(FactorySample::Sine));
        assert_eq!(sample_name(&r.preset.sample), "sine.wav");
        assert!(r.load().is_ok());
    }

    #[test]
    fn sample_replaces_the_preset_sample_and_keeps_its_params() {
        let r = request(&["--preset", "Warm Pad", "--sample", "/x/voz.wav"]).unwrap();
        let pad = sampler_factory("Warm Pad").unwrap();
        assert_eq!(r.preset.values, pad.values);
        assert_eq!(r.preset.sample, SampleRef::Path("/x/voz.wav".into()));
        assert_eq!(sample_name(&r.preset.sample), "voz.wav");
    }

    #[test]
    fn a_preset_without_sample_is_a_usage_error() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("vacio.json");
        std::fs::write(
            &file,
            sinte_preset::sampler::sampler_to_json(&SamplerPreset::defaults("Vacío")),
        )
        .unwrap();
        let error = request(&["--preset", file.to_str().unwrap()]).unwrap_err();
        assert!(matches!(error, RenderError::NoSample(ref n) if n == "Vacío"));
        assert!(error.is_usage());
        let error = request(&["--preset", "No existe"]).unwrap_err();
        assert!(matches!(
            error,
            RenderError::Preset(_, PresetError::NotFound)
        ));
    }

    #[test]
    fn same_request_same_samples() {
        let r = request(&["--sample", "x.wav", "--duration", "0.2", "--tail", "0.2"]).unwrap();
        let collect = || {
            let mut all = Vec::new();
            r.render_frames(sine(), |chunk| all.extend_from_slice(chunk));
            all
        };
        let first = collect();
        assert_eq!(first.len(), 19_200);
        assert!(first.iter().any(|f| f.l.abs() > 0.05));
        assert_eq!(first, collect());
    }
}
