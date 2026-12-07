//! Errores tipados del backend de audio y MIDI.

use sinte_core::SampleRateError;
use thiserror::Error;

/// Error al preparar o arrancar la salida de audio.
#[derive(Debug, Error)]
pub enum AudioError {
    /// No hay dispositivo de salida por defecto.
    #[error("no hay dispositivo de salida de audio")]
    NoOutputDevice,
    /// No se pudo consultar la configuración del dispositivo.
    #[error("no se pudo leer la configuración del dispositivo: {0}")]
    Config(String),
    /// El formato de muestra del dispositivo no está soportado.
    #[error("formato de muestra no soportado: {0}")]
    UnsupportedFormat(String),
    /// La frecuencia de muestreo del dispositivo es inválida.
    #[error(transparent)]
    SampleRate(#[from] SampleRateError),
    /// El dispositivo no informa de canales.
    #[error("el dispositivo no tiene canales de salida")]
    NoChannels,
    /// Fallo al construir el stream.
    #[error("no se pudo crear el stream de audio: {0}")]
    Build(String),
    /// Fallo al arrancar el stream.
    #[error("no se pudo arrancar el stream de audio: {0}")]
    Play(String),
}

/// Error de la entrada MIDI.
#[derive(Debug, Error)]
pub enum MidiError {
    /// No se pudo inicializar el subsistema MIDI.
    #[error("no se pudo inicializar MIDI: {0}")]
    Init(String),
    /// No hay puertos de entrada.
    #[error("no hay puertos MIDI de entrada")]
    NoPorts,
    /// Ningún puerto coincide con el filtro.
    #[error("ningún puerto MIDI coincide con «{0}»")]
    PortNotFound(String),
    /// Fallo al conectar.
    #[error("no se pudo conectar al puerto MIDI: {0}")]
    Connect(String),
}
