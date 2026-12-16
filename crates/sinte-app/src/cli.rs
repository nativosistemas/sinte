//! Contrato de línea de comandos (`contracts/cli.md`). Los rangos se validan aquí (frontera)
//! y otra vez en el dominio (`RenderRequest`), defensa en profundidad.

use clap::{Args, Parser, Subcommand, ValueEnum};
use sinte_core::{ChorusMode, FilterType, LfoWave, Waveform};
use std::path::PathBuf;

/// Longitud máxima del filtro de puerto MIDI.
const MAX_PORT_FILTER_CHARS: usize = 128;

/// Sintetizador de un oscilador.
#[derive(Debug, Parser)]
#[command(
    name = "sinte-osc",
    version,
    about = "Sinte Osc: sintetizador de un oscilador escrito en Rust"
)]
pub struct Cli {
    /// Formato de los logs en stderr.
    #[arg(long, value_enum, default_value_t = LogFormat::Pretty, global = true)]
    pub log_format: LogFormat,
    /// Nivel de log si `RUST_LOG` no está definido.
    #[arg(long, value_enum, default_value_t = LogLevel::Info, global = true)]
    pub log_level: LogLevel,
    /// Comando (por defecto `play`).
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Subcomandos.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Abre la GUI y el audio en tiempo real.
    Play(PlayArgs),
    /// Renderiza una nota a un WAV estéreo f32 (sin audio ni pantalla).
    #[command(allow_negative_numbers = true)]
    Render(RenderArgs),
    /// Lista dispositivos de salida de audio y puertos MIDI de entrada.
    Devices,
    /// Lista los presets de fábrica y de usuario.
    Presets,
}

impl Command {
    /// Nombre estable del comando para logs.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Play(_) => "play",
            Self::Render(_) => "render",
            Self::Devices => "devices",
            Self::Presets => "presets",
        }
    }
}

/// Formato de logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LogFormat {
    /// Texto legible.
    Pretty,
    /// Una línea JSON por evento.
    Json,
}

/// Nivel de log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LogLevel {
    /// Solo errores.
    Error,
    /// Avisos y errores.
    Warn,
    /// Información general.
    Info,
    /// Depuración.
    Debug,
    /// Traza detallada.
    Trace,
}

impl LogLevel {
    /// Directiva para `EnvFilter`.
    pub const fn as_directive(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }
}

/// Argumentos de `play`.
#[derive(Debug, Clone, Args)]
pub struct PlayArgs {
    /// Subcadena del nombre del puerto MIDI (por defecto, el primero).
    #[arg(long, value_parser = port_filter)]
    pub midi_port: Option<String>,
    /// No conectar MIDI.
    #[arg(long)]
    pub no_midi: bool,
    /// Segundos entre logs `engine_metrics`.
    #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u64).range(1..=3600))]
    pub metrics_interval: u64,
    /// Smoke test: captura la ventana en un archivo `.ppm` y cierra.
    #[arg(long, hide = true, value_parser = ppm_path)]
    pub screenshot: Option<PathBuf>,
}

impl Default for PlayArgs {
    fn default() -> Self {
        Self {
            midi_port: None,
            no_midi: false,
            metrics_interval: 10,
            screenshot: None,
        }
    }
}

/// Forma de onda en la línea de comandos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum WaveformArg {
    /// Senoidal.
    Sine,
    /// Triangular.
    Triangle,
    /// Cuadrada.
    Square,
    /// Pulso (ancho `--pw`, 25 % por defecto).
    Pulse,
    /// Sierra.
    Saw,
    /// Ruido blanco.
    Noise,
    /// Sierra y pulso a la vez (estilo Juno).
    SawPulse,
    /// Cuerda pulsada, Karplus-Strong (tono con `--pluck-tone`).
    Pluck,
}

impl From<WaveformArg> for Waveform {
    fn from(w: WaveformArg) -> Self {
        match w {
            WaveformArg::Sine => Self::Sine,
            WaveformArg::Triangle => Self::Triangle,
            WaveformArg::Square => Self::Square,
            WaveformArg::Pulse => Self::Pulse,
            WaveformArg::Saw => Self::Saw,
            WaveformArg::Noise => Self::Noise,
            WaveformArg::SawPulse => Self::SawPulse,
            WaveformArg::Pluck => Self::Pluck,
        }
    }
}

/// Modo del filtro en la línea de comandos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FilterArg {
    /// Paso bajo.
    Lp,
    /// Paso banda.
    Bp,
    /// Paso alto.
    Hp,
}

impl From<FilterArg> for FilterType {
    fn from(f: FilterArg) -> Self {
        match f {
            FilterArg::Lp => Self::LowPass,
            FilterArg::Bp => Self::BandPass,
            FilterArg::Hp => Self::HighPass,
        }
    }
}

/// Forma del LFO en la línea de comandos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LfoWaveArg {
    /// Senoidal.
    Sine,
    /// Triangular.
    Triangle,
    /// Cuadrada.
    Square,
    /// Sierra descendente.
    Saw,
    /// Muestreo y retención (aleatorio escalonado).
    SampleHold,
}

impl From<LfoWaveArg> for LfoWave {
    fn from(w: LfoWaveArg) -> Self {
        match w {
            LfoWaveArg::Sine => Self::Sine,
            LfoWaveArg::Triangle => Self::Triangle,
            LfoWaveArg::Square => Self::Square,
            LfoWaveArg::Saw => Self::Saw,
            LfoWaveArg::SampleHold => Self::SampleHold,
        }
    }
}

/// Modo del chorus en la línea de comandos (spec 012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ChorusArg {
    /// Apagado.
    Off,
    /// Modo I.
    #[value(name = "1")]
    One,
    /// Modo II.
    #[value(name = "2")]
    Two,
    /// Modos I + II.
    #[value(name = "12")]
    Both,
}

impl From<ChorusArg> for ChorusMode {
    fn from(c: ChorusArg) -> Self {
        match c {
            ChorusArg::Off => Self::Off,
            ChorusArg::One => Self::One,
            ChorusArg::Two => Self::Two,
            ChorusArg::Both => Self::Both,
        }
    }
}

/// Argumentos de `render`.
#[derive(Debug, Clone, Args)]
pub struct RenderArgs {
    /// Archivo WAV de salida.
    pub output: PathBuf,
    /// Preset: nombre (fábrica o usuario) o ruta a un `.json`. Incompatible con las
    /// opciones de sonido.
    #[arg(long, value_parser = preset_ref, conflicts_with_all = SOUND_ARGS)]
    pub preset: Option<String>,
    /// Nota MIDI (0–127).
    #[arg(long, default_value_t = 69, value_parser = clap::value_parser!(u8).range(0..=127))]
    pub note: u8,
    /// Duración en segundos (0, 60].
    #[arg(long, default_value_t = 1.0, value_parser = seconds)]
    pub seconds: f32,
    /// Segundos extra tras soltar la nota, para las colas de delay / reverb (0..30).
    #[arg(long, default_value_t = 0.0, value_parser = tail)]
    pub tail: f32,
    /// Frecuencia de muestreo (44100, 48000, 88200, 96000).
    #[arg(long, default_value_t = 48_000, value_parser = sample_rate)]
    pub sample_rate: u32,
    /// Forma de onda.
    #[arg(long, value_enum, default_value_t = WaveformArg::Sine)]
    pub waveform: WaveformArg,
    /// Afinación gruesa en semitonos (−24..24).
    #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(i8).range(-24..=24))]
    pub coarse: i8,
    /// Afinación fina en cents (−100..100).
    #[arg(long, default_value_t = 0.0, value_parser = fine)]
    pub fine: f32,
    /// Desafinación estéreo en cents (−50..50).
    #[arg(long, default_value_t = 0.0, value_parser = detune)]
    pub detune: f32,
    /// Desfase de fase en ciclos (0..1).
    #[arg(long, default_value_t = 0.0, value_parser = unit)]
    pub phase_offset: f32,
    /// Desfase del canal derecho en ciclos (0..1).
    #[arg(long, default_value_t = 0.0, value_parser = unit)]
    pub stereo_phase: f32,
    /// Aleatoriedad de fase inicial (0..1).
    #[arg(long, default_value_t = 0.0, value_parser = unit)]
    pub phase_rand: f32,
    /// Invierte la polaridad.
    #[arg(long)]
    pub invert: bool,
    /// Panorama (−1..1).
    #[arg(long, default_value_t = 0.0, value_parser = bipolar)]
    pub pan: f32,
    /// Volumen lineal (0..1).
    #[arg(long, default_value_t = 0.8, value_parser = unit)]
    pub volume: f32,
    /// Modo del filtro.
    #[arg(long, value_enum, default_value_t = FilterArg::Lp)]
    pub filter: FilterArg,
    /// Frecuencia de corte del filtro en Hz (20..20000).
    #[arg(long, default_value_t = 20_000.0, value_parser = cutoff)]
    pub cutoff: f32,
    /// Resonancia del filtro (0..1).
    #[arg(long, default_value_t = 0.0, value_parser = unit)]
    pub resonance: f32,
    /// Cantidad de envolvente del filtro (−1..1, ±8 octavas).
    #[arg(long, default_value_t = 0.0, value_parser = bipolar)]
    pub filter_env_amount: f32,
    /// Seguimiento de teclado del corte (0..1).
    #[arg(long, default_value_t = 0.0, value_parser = unit)]
    pub key_track: f32,
    /// Forma del LFO.
    #[arg(long, value_enum, default_value_t = LfoWaveArg::Sine)]
    pub lfo_wave: LfoWaveArg,
    /// Velocidad del LFO en Hz (0.05..20).
    #[arg(long, default_value_t = 5.0, value_parser = lfo_rate)]
    pub lfo_rate: f32,
    /// Vibrato: desviación de pico en cents (0..200).
    #[arg(long, default_value_t = 0.0, value_parser = vibrato)]
    pub vibrato: f32,
    /// Trémolo (0..1).
    #[arg(long, default_value_t = 0.0, value_parser = unit)]
    pub tremolo: f32,
    /// LFO sobre el corte del filtro (0..1, ±4 octavas).
    #[arg(long, default_value_t = 0.0, value_parser = unit)]
    pub lfo_filter: f32,
    /// Tiempo del delay en ms (10..2000).
    #[arg(long, default_value_t = 375.0, value_parser = delay_time)]
    pub delay_time: f32,
    /// Realimentación del delay (0..0.9).
    #[arg(long, default_value_t = 0.35, value_parser = delay_feedback)]
    pub delay_feedback: f32,
    /// Mezcla del delay (0..1).
    #[arg(long, default_value_t = 0.0, value_parser = unit)]
    pub delay_mix: f32,
    /// Tamaño de la reverb (0..1).
    #[arg(long, default_value_t = 0.5, value_parser = unit)]
    pub reverb_size: f32,
    /// Amortiguación de la reverb (0..1).
    #[arg(long, default_value_t = 0.5, value_parser = unit)]
    pub reverb_damp: f32,
    /// Mezcla de la reverb (0..1).
    #[arg(long, default_value_t = 0.0, value_parser = unit)]
    pub reverb_mix: f32,
    /// Nivel del sub-oscilador, una octava abajo (0..1).
    #[arg(long, default_value_t = 0.0, value_parser = unit)]
    pub sub: f32,
    /// Ancho del pulso de las ondas `pulse` y `saw-pulse` (0.05..0.5).
    #[arg(long, default_value_t = 0.25, value_parser = pulse_width)]
    pub pw: f32,
    /// Tono de la cuerda pulsada, de oscura y corta (0) a brillante y larga (1).
    #[arg(long, default_value_t = sinte_core::constants::DEFAULT_PLUCK_TONE, value_parser = unit)]
    pub pluck_tone: f32,
    /// LFO sobre el ancho del pulso, PWM (0..1).
    #[arg(long, default_value_t = 0.0, value_parser = unit)]
    pub lfo_pwm: f32,
    /// Chorus estilo Juno: off, 1, 2 o 12 (I+II).
    #[arg(long, value_enum, default_value_t = ChorusArg::Off)]
    pub chorus: ChorusArg,
    /// Semilla del generador aleatorio (ruido, PHASE RAND y LFO S&H).
    #[arg(long, default_value_t = 0)]
    pub seed: u64,
    /// Sobrescribe el archivo de salida si existe.
    #[arg(long)]
    pub force: bool,
}

fn float_in(text: &str, min: f32, max: f32, exclusive_min: bool) -> Result<f32, String> {
    let value: f32 = text
        .trim()
        .parse()
        .map_err(|_| format!("«{text}» no es un número"))?;
    let above_min = if exclusive_min {
        value > min
    } else {
        value >= min
    };
    if value.is_finite() && above_min && value <= max {
        Ok(value)
    } else {
        let open = if exclusive_min { '(' } else { '[' };
        Err(format!("{value} fuera de rango {open}{min}, {max}]"))
    }
}

pub(crate) fn seconds(text: &str) -> Result<f32, String> {
    float_in(text, 0.0, 60.0, true)
}
fn fine(text: &str) -> Result<f32, String> {
    float_in(text, -100.0, 100.0, false)
}
fn detune(text: &str) -> Result<f32, String> {
    float_in(text, -50.0, 50.0, false)
}
fn pulse_width(text: &str) -> Result<f32, String> {
    float_in(text, sinte_core::constants::MIN_PULSE_DUTY, 0.5, false)
}

fn unit(text: &str) -> Result<f32, String> {
    float_in(text, 0.0, 1.0, false)
}
fn cutoff(text: &str) -> Result<f32, String> {
    float_in(text, 20.0, 20_000.0, false)
}
pub(crate) fn tail(text: &str) -> Result<f32, String> {
    float_in(text, 0.0, 30.0, false)
}
fn delay_time(text: &str) -> Result<f32, String> {
    float_in(text, 10.0, 2_000.0, false)
}
fn delay_feedback(text: &str) -> Result<f32, String> {
    float_in(text, 0.0, 0.9, false)
}
fn lfo_rate(text: &str) -> Result<f32, String> {
    float_in(text, 0.05, 20.0, false)
}
fn vibrato(text: &str) -> Result<f32, String> {
    float_in(text, 0.0, 200.0, false)
}
fn bipolar(text: &str) -> Result<f32, String> {
    float_in(text, -1.0, 1.0, false)
}

pub(crate) fn sample_rate(text: &str) -> Result<u32, String> {
    let hz: u32 = text
        .trim()
        .parse()
        .map_err(|_| format!("«{text}» no es un entero"))?;
    sinte_core::SampleRate::for_render(hz)
        .map(sinte_core::SampleRate::hz)
        .map_err(|e| e.to_string())
}

fn ppm_path(text: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(text);
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("ppm"))
    {
        Ok(path)
    } else {
        Err("la captura debe tener extensión .ppm".into())
    }
}

/// Opciones de sonido que `--preset` sustituye.
const SOUND_ARGS: [&str; 31] = [
    "waveform",
    "coarse",
    "fine",
    "detune",
    "phase_offset",
    "stereo_phase",
    "phase_rand",
    "invert",
    "pan",
    "volume",
    "filter",
    "cutoff",
    "resonance",
    "filter_env_amount",
    "key_track",
    "lfo_wave",
    "lfo_rate",
    "vibrato",
    "tremolo",
    "lfo_filter",
    "delay_time",
    "delay_feedback",
    "delay_mix",
    "reverb_size",
    "reverb_damp",
    "reverb_mix",
    "sub",
    "pw",
    "pluck_tone",
    "lfo_pwm",
    "chorus",
];

fn preset_ref(text: &str) -> Result<String, String> {
    if text.trim().is_empty() {
        Err("el preset no puede estar vacío".into())
    } else if text.chars().count() > 4_096 || text.chars().any(char::is_control) {
        Err("referencia de preset no válida".into())
    } else {
        Ok(text.to_owned())
    }
}

fn port_filter(text: &str) -> Result<String, String> {
    if text.chars().count() > MAX_PORT_FILTER_CHARS {
        Err(format!("máximo {MAX_PORT_FILTER_CHARS} caracteres"))
    } else if text.chars().any(char::is_control) {
        Err("no se admiten caracteres de control".into())
    } else {
        Ok(text.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn float_ranges() {
        assert!(seconds("0").is_err());
        assert_eq!(seconds("60"), Ok(60.0));
        assert!(seconds("60.1").is_err());
        assert!(seconds("NaN").is_err());
        assert!(seconds("inf").is_err());
        assert!(fine("-100").is_ok());
        assert!(bipolar("1.5").is_err());
        assert!(unit("abc").is_err());
        assert!(cutoff("19").is_err());
        assert_eq!(cutoff("20000"), Ok(20_000.0));
        assert!(lfo_rate("0.01").is_err());
        assert_eq!(lfo_rate("0.05"), Ok(0.05));
        assert!(vibrato("201").is_err());
        assert!(delay_time("5").is_err());
        assert!(delay_feedback("0.95").is_err());
    }

    #[test]
    fn sample_rate_whitelist() {
        assert_eq!(sample_rate("44100"), Ok(44_100));
        assert!(sample_rate("22050").is_err());
        assert!(sample_rate("-1").is_err());
    }

    #[test]
    fn screenshot_path_must_be_ppm() {
        assert!(ppm_path("a.ppm").is_ok());
        assert!(ppm_path("a.png").is_err());
    }

    #[test]
    fn port_filter_validation() {
        assert!(port_filter("Keystation").is_ok());
        assert!(port_filter(&"x".repeat(129)).is_err());
        assert!(port_filter("a\u{1b}[31m").is_err());
    }

    #[test]
    fn negative_numbers_are_values() {
        let cli = Cli::try_parse_from([
            "sinte-osc",
            "render",
            "--coarse",
            "-12",
            "--pan",
            "-0.5",
            "o.wav",
        ])
        .unwrap();
        let Some(Command::Render(args)) = cli.command else {
            panic!("render esperado")
        };
        assert_eq!(args.coarse, -12);
        assert!((args.pan + 0.5).abs() < f32::EPSILON);
    }
}
