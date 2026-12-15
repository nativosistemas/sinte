//! Render a WAV de las herramientas (research R2): todo pasa por el motor de Sinte Studio
//! (`sinte_preset::studio::render`), con semilla fija y duración acotada.

use crate::args::{Args, opt_integer, opt_number, opt_text};
use crate::error::{ToolError, ToolResult};
use crate::workspace::{FileKind, Workspace};
use serde_json::{Value, json};
use sinte_core::constants::TICKS_PER_BEAT;
use sinte_core::drums::sequencer::frames_until_ceil;
use sinte_core::studio::time::frames_per_beat;
use sinte_core::{SampleRate, StereoFrame};
use sinte_preset::studio::Project;
use sinte_preset::studio::render::write_wav;
use std::time::Instant;

/// Duración máxima del render de un instrumento (Osc, Drums, Sampler), en segundos.
pub const MAX_INSTRUMENT_RENDER_SECONDS: u32 = 60;
/// Duración máxima de la exportación de un proyecto de Studio, en segundos.
pub const MAX_SONG_RENDER_SECONDS: u32 = 300;
/// Cola máxima tras el final, en segundos.
pub const MAX_TAIL_SECONDS: f64 = 10.0;
/// Cola por defecto, en segundos (como el EXPORT del estudio).
pub const DEFAULT_TAIL_SECONDS: f64 = 2.0;
/// Frecuencia de muestreo por defecto.
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
/// Frames por bloque de render.
const RENDER_BLOCK_FRAMES: usize = 512;

/// Argumentos comunes de las herramientas que renderizan.
pub const RENDER_KEYS: [&str; 4] = ["output", "sample_rate", "tail_seconds", "overwrite"];

/// Opciones de render validadas.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderOptions {
    /// Nombre del WAV (sin extensión).
    pub output: String,
    /// Frecuencia de muestreo.
    pub sample_rate: SampleRate,
    /// Cola tras el final, en segundos.
    pub tail_seconds: f64,
    /// Sobrescribir si existe.
    pub overwrite: bool,
}

impl RenderOptions {
    /// Lee `output`, `sample_rate`, `tail_seconds` y `overwrite`; `default_output` es el nombre
    /// del WAV si no se da `output`.
    ///
    /// # Errors
    /// [`ToolError`] si alguno no es válido.
    pub fn from_args(args: &Args, default_output: &str) -> ToolResult<Self> {
        let output = opt_text(args, "output")?.unwrap_or(default_output);
        let output = sinte_preset::validate_name(output)
            .map_err(|e| ToolError::new(format!("«output»: {e}")))?;
        let hz = opt_integer(args, "sample_rate", 1, u64::from(u32::MAX))?
            .and_then(|hz| u32::try_from(hz).ok())
            .unwrap_or(DEFAULT_SAMPLE_RATE_HZ);
        let sample_rate = SampleRate::for_render(hz).map_err(|e| ToolError::new(e.to_string()))?;
        Ok(Self {
            output,
            sample_rate,
            tail_seconds: opt_number(args, "tail_seconds", 0.0, MAX_TAIL_SECONDS)?
                .unwrap_or(DEFAULT_TAIL_SECONDS),
            overwrite: crate::args::flag(args, "overwrite", false)?,
        })
    }

    /// Frames de la cola.
    pub fn tail_frames(&self) -> u64 {
        frames_until_ceil(self.tail_seconds, self.sample_rate.as_f64())
    }
}

/// Frames que duran `ticks` a `tempo` BPM.
pub fn frames_for_ticks(ticks: u64, tempo: f32, sample_rate: SampleRate) -> u64 {
    // ≤ 2²¹ ticks: exacto en `f64`.
    #[allow(clippy::cast_precision_loss)]
    let beats = ticks as f64 / TICKS_PER_BEAT as f64;
    frames_until_ceil(beats, frames_per_beat(tempo, sample_rate))
}

/// Renderiza `frames` frames de `project` (más la cola) a `<carpeta>/wav/<output>.wav`, si no
/// pasa de `max_seconds`. Devuelve el resumen para la respuesta.
///
/// # Errors
/// [`ToolError`] si es demasiado largo, si el WAV ya existe o si falla la escritura.
pub fn render_to_wav(
    workspace: &Workspace,
    project: &Project,
    frames: u64,
    options: &RenderOptions,
    max_seconds: u32,
) -> ToolResult<Value> {
    let rate = options.sample_rate;
    let total = frames.saturating_add(options.tail_frames());
    let max = u64::from(rate.hz()).saturating_mul(u64::from(max_seconds));
    let seconds = |frames: u64| {
        // ≤ 2⁵³ frames: exacto en `f64`.
        #[allow(clippy::cast_precision_loss)]
        let s = frames as f64 / rate.as_f64();
        s
    };
    if total > max {
        return Err(ToolError::new(format!(
            "el render duraría {:.1} s; el máximo es {max_seconds} s",
            seconds(total)
        )));
    }
    let started = Instant::now();
    let path = workspace.write_with(FileKind::Wav, &options.output, options.overwrite, |out| {
        let mut block = [StereoFrame::SILENCE; RENDER_BLOCK_FRAMES];
        write_wav(project, rate, total, None, &mut block, out)
            .map(|_| ())
            .map_err(|e| ToolError::new(format!("no se pudo escribir el WAV: {e}")))
    })?;
    Ok(json!({
        "path": path.display().to_string(),
        "seconds": (seconds(total) * 1000.0).round() / 1000.0,
        "frames": total,
        "sample_rate": rate.hz(),
        "elapsed_ms": u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(args: Value) -> ToolResult<RenderOptions> {
        let args = match args {
            Value::Object(map) => map,
            _ => Args::new(),
        };
        RenderOptions::from_args(&args, "Bajo")
    }

    #[test]
    fn defaults_and_validation() {
        let o = options(json!({})).unwrap();
        assert_eq!(o.output, "Bajo");
        assert_eq!(o.sample_rate.hz(), 48_000);
        assert!((o.tail_seconds - 2.0).abs() < 1e-9);
        assert!(!o.overwrite);
        assert_eq!(o.tail_frames(), 96_000);
        let o =
            options(json!({"output": "Otro", "sample_rate": 44100, "tail_seconds": 0})).unwrap();
        assert_eq!(
            (o.output.as_str(), o.sample_rate.hz(), o.tail_frames()),
            ("Otro", 44_100, 0)
        );
        assert!(options(json!({"sample_rate": 22050})).is_err());
        assert!(options(json!({"tail_seconds": 11})).is_err());
        assert!(options(json!({"output": "../x"})).is_err());
    }

    #[test]
    fn ticks_to_frames() {
        let rate = SampleRate::for_render(48_000).unwrap();
        assert_eq!(frames_for_ticks(960, 120.0, rate), 24_000);
        assert_eq!(frames_for_ticks(0, 120.0, rate), 0);
    }

    #[test]
    fn too_long_renders_are_refused_before_writing() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::open(dir.path()).unwrap();
        let o = options(json!({"tail_seconds": 0})).unwrap();
        let error = render_to_wav(&ws, &Project::empty("x"), 48_000 * 61, &o, 60).unwrap_err();
        assert!(error.0.contains("máximo es 60 s"), "{error}");
        assert!(!dir.path().join("wav").exists());
    }
}
