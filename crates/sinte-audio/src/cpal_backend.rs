//! Salida de audio con `cpal`. El callback solo llama a [`AudioProcessor::process`] y
//! publica métricas en atómicos; los errores del stream se clasifican sin registrar logs.

use crate::error::AudioError;
use crate::processor::AudioProcessor;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig};
use sinte_core::constants::{
    WEB_AUDIO_BUFFER_FRAMES, WEB_AUDIO_CHANNELS, WEB_AUDIO_SAMPLE_RATE_HZ,
};
use sinte_core::{
    Engine, EngineMetrics, EventConsumer, Instrument, OscillatorParams, ParamSource, SampleRate,
    StreamErrorKind, StreamState,
};
use std::sync::Arc;
// En wasm32 `std::time::Instant::now` entra en pánico; `web_time` usa `performance.now()`
// allí y es el `Instant` de `std` en el resto de plataformas.
use web_time::Instant;

/// Ajustes del stream que pide la raíz de composición. Lo que queda en `None` lo decide el
/// dispositivo (comportamiento por defecto de las aplicaciones nativas).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StreamRequest {
    /// Número de canales.
    pub channels: Option<u16>,
    /// Frecuencia de muestreo, en Hz (se valida con la lista blanca del core).
    pub sample_rate_hz: Option<u32>,
    /// Tamaño fijo de búfer, en frames.
    pub buffer_frames: Option<u32>,
}

impl StreamRequest {
    /// Stream de la versión web (spec 015): estéreo, 48 kHz y búfer fijo.
    pub const WEB: Self = Self {
        channels: Some(WEB_AUDIO_CHANNELS),
        sample_rate_hz: Some(WEB_AUDIO_SAMPLE_RATE_HZ),
        buffer_frames: Some(WEB_AUDIO_BUFFER_FRAMES),
    };

    /// Aplica la petición sobre la configuración por defecto del dispositivo.
    pub fn apply(self, mut config: StreamConfig) -> StreamConfig {
        if let Some(channels) = self.channels {
            config.channels = channels;
        }
        if let Some(hz) = self.sample_rate_hz {
            config.sample_rate = hz;
        }
        if let Some(frames) = self.buffer_frames {
            config.buffer_size = cpal::BufferSize::Fixed(frames);
        }
        config
    }
}

/// Descripción del stream abierto (para logs y GUI).
#[derive(Debug, Clone)]
pub struct OutputInfo {
    /// Nombre del dispositivo.
    pub device: String,
    /// Frecuencia de muestreo validada.
    pub sample_rate: SampleRate,
    /// Número de canales.
    pub channels: u16,
    /// Formato de muestra del dispositivo.
    pub sample_format: String,
    /// Tamaño de búfer informado por el dispositivo.
    pub buffer_size: String,
}

/// Stream de audio en marcha. Al soltarlo, el stream se detiene.
///
/// No es `Send` en todas las plataformas: debe vivir en el hilo que lo creó.
pub struct AudioOutput {
    _stream: cpal::Stream,
    info: OutputInfo,
    metrics: Arc<EngineMetrics>,
}

impl std::fmt::Debug for AudioOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioOutput")
            .field("info", &self.info)
            .finish_non_exhaustive()
    }
}

impl AudioOutput {
    /// Información del stream.
    pub fn info(&self) -> &OutputInfo {
        &self.info
    }
}

impl Drop for AudioOutput {
    fn drop(&mut self) {
        self.metrics.set_state(StreamState::Stopped);
    }
}

/// Clasifica un error de `cpal` en la categoría de métricas (puro, testeable).
pub fn classify_error(kind: ErrorKind) -> StreamErrorKind {
    match kind {
        ErrorKind::Xrun => StreamErrorKind::Xrun,
        ErrorKind::DeviceNotAvailable
        | ErrorKind::HostUnavailable
        | ErrorKind::StreamInvalidated => StreamErrorKind::DeviceLost,
        _ => StreamErrorKind::Backend,
    }
}

/// Presupuesto de tiempo (ns) de un callback de `frames` frames.
pub fn callback_budget_ns(frames: usize, sample_rate_hz: u32) -> u64 {
    if sample_rate_hz == 0 {
        return 0;
    }
    let frames = u64::try_from(frames).unwrap_or(u64::MAX);
    frames.saturating_mul(1_000_000_000) / u64::from(sample_rate_hz)
}

/// Lista los nombres de los dispositivos de salida del host por defecto.
///
/// # Errors
/// [`AudioError::Config`] si el host no puede enumerar dispositivos.
pub fn list_output_devices() -> Result<Vec<String>, AudioError> {
    let host = cpal::default_host();
    let devices = host
        .output_devices()
        .map_err(|e| AudioError::Config(e.to_string()))?;
    Ok(devices.map(|d| d.to_string()).collect())
}

/// Abre el dispositivo de salida por defecto y arranca el stream.
///
/// # Errors
/// Cualquier [`AudioError`] si no hay dispositivo, el formato no está soportado o el stream falla.
pub fn start_output<P>(
    params: Arc<P>,
    consumers: Vec<EventConsumer>,
    metrics: Arc<EngineMetrics>,
    seed: u64,
) -> Result<AudioOutput, AudioError>
where
    P: ParamSource<Snapshot = OscillatorParams> + 'static,
{
    start_output_with(params, consumers, metrics, |sample_rate| {
        Engine::new(sample_rate, seed)
    })
}

/// Como [`start_output`], con cualquier motor: `make_engine` lo crea a la frecuencia del
/// dispositivo, antes de arrancar el stream (todas sus reservas ocurren aquí).
///
/// # Errors
/// Cualquier [`AudioError`] si no hay dispositivo, el formato no está soportado o el stream falla.
pub fn start_output_with<I, P>(
    params: Arc<P>,
    consumers: Vec<EventConsumer>,
    metrics: Arc<EngineMetrics>,
    make_engine: impl FnOnce(SampleRate) -> I,
) -> Result<AudioOutput, AudioError>
where
    I: Instrument + 'static,
    P: ParamSource<Snapshot = I::Params> + 'static,
{
    start_output_requested(
        params,
        consumers,
        metrics,
        StreamRequest::default(),
        make_engine,
    )
}

/// Como [`start_output_with`], pidiendo al dispositivo los ajustes de `request` (la versión
/// web fija canales, frecuencia y búfer: [`StreamRequest::WEB`]).
///
/// # Errors
/// Cualquier [`AudioError`] si no hay dispositivo, el formato o la frecuencia no están
/// soportados o el stream falla.
pub fn start_output_requested<I, P>(
    params: Arc<P>,
    consumers: Vec<EventConsumer>,
    metrics: Arc<EngineMetrics>,
    request: StreamRequest,
    make_engine: impl FnOnce(SampleRate) -> I,
) -> Result<AudioOutput, AudioError>
where
    I: Instrument + 'static,
    P: ParamSource<Snapshot = I::Params> + 'static,
{
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or(AudioError::NoOutputDevice)?;
    let supported = device
        .default_output_config()
        .map_err(|e| AudioError::Config(e.to_string()))?;
    let config = request.apply(supported.config());
    let sample_rate = SampleRate::for_device(config.sample_rate)?;
    if config.channels == 0 {
        return Err(AudioError::NoChannels);
    }
    let processor = AudioProcessor::new(make_engine(sample_rate), params, consumers);
    let format = supported.sample_format();
    let stream = match format {
        SampleFormat::F32 => build::<f32, I, P>(&device, config, processor, &metrics),
        SampleFormat::I16 => build::<i16, I, P>(&device, config, processor, &metrics),
        SampleFormat::U16 => build::<u16, I, P>(&device, config, processor, &metrics),
        SampleFormat::I32 => build::<i32, I, P>(&device, config, processor, &metrics),
        other => Err(AudioError::UnsupportedFormat(other.to_string())),
    }?;
    stream.play().map_err(|e| AudioError::Play(e.to_string()))?;
    metrics.set_state(StreamState::Running);
    let info = OutputInfo {
        device: device.to_string(),
        sample_rate,
        channels: config.channels,
        sample_format: format.to_string(),
        buffer_size: match config.buffer_size {
            cpal::BufferSize::Fixed(frames) => format!("{frames} frames"),
            cpal::BufferSize::Default => format!("{:?}", supported.buffer_size()),
        },
    };
    Ok(AudioOutput {
        _stream: stream,
        info,
        metrics,
    })
}

fn build<T, I, P>(
    device: &cpal::Device,
    config: StreamConfig,
    mut processor: AudioProcessor<P, I>,
    metrics: &Arc<EngineMetrics>,
) -> Result<cpal::Stream, AudioError>
where
    T: SizedSample + FromSample<f32>,
    I: Instrument + 'static,
    P: ParamSource<Snapshot = I::Params> + 'static,
{
    let channels = usize::from(config.channels);
    let sample_rate_hz = config.sample_rate;
    let data_metrics = Arc::clone(metrics);
    let error_metrics = Arc::clone(metrics);
    device
        .build_output_stream::<T, _, _>(
            config,
            move |data: &mut [T], _info| {
                // `Instant::now` usa el reloj monotónico (vDSO): no bloquea ni reserva.
                let start = Instant::now();
                processor.process(data, channels);
                data_metrics.set_active_voices(processor.engine().active_voices());
                let peak = processor.take_peak();
                data_metrics.record_output_peak(peak.l, peak.r);
                let frames = data.len() / channels;
                let elapsed = u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
                data_metrics.record_callback(
                    u64::try_from(frames).unwrap_or(u64::MAX),
                    elapsed,
                    callback_budget_ns(frames, sample_rate_hz),
                );
            },
            move |error| error_metrics.record_stream_error(classify_error(error.kind())),
            None,
        )
        .map_err(|e| AudioError::Build(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device_default() -> StreamConfig {
        StreamConfig {
            channels: 6,
            sample_rate: 44_100,
            buffer_size: cpal::BufferSize::Default,
        }
    }

    #[test]
    fn default_request_keeps_the_device_config() {
        assert_eq!(
            StreamRequest::default().apply(device_default()),
            device_default()
        );
    }

    #[test]
    fn web_request_fixes_channels_rate_and_buffer() {
        let config = StreamRequest::WEB.apply(device_default());
        assert_eq!(config.channels, 2);
        assert_eq!(config.sample_rate, 48_000);
        assert_eq!(config.buffer_size, cpal::BufferSize::Fixed(1024));
    }

    #[test]
    fn budget_for_512_frames_at_48k() {
        assert_eq!(callback_budget_ns(480, 48_000), 10_000_000);
        assert_eq!(callback_budget_ns(512, 0), 0);
    }

    #[test]
    fn error_classification() {
        assert_eq!(classify_error(ErrorKind::Xrun), StreamErrorKind::Xrun);
        assert_eq!(
            classify_error(ErrorKind::DeviceNotAvailable),
            StreamErrorKind::DeviceLost
        );
        assert_eq!(
            classify_error(ErrorKind::BackendError),
            StreamErrorKind::Backend
        );
    }
}
