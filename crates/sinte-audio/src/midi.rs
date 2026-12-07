//! Entrada MIDI en vivo con `midir`. El parseo vive en [`sinte_core::midi`] (función pura).

use crate::error::MidiError;
use midir::{Ignore, MidiInput, MidiInputConnection};
use sinte_core::{EventProducer, NoteSink, parse_midi};

const CLIENT_NAME: &str = "sinte";
/// Conexión MIDI activa; se cierra al soltarla.
pub struct MidiConnection {
    _connection: MidiInputConnection<EventProducer>,
    port: String,
}

impl std::fmt::Debug for MidiConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MidiConnection")
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

impl MidiConnection {
    /// Nombre del puerto conectado.
    pub fn port(&self) -> &str {
        &self.port
    }
}

fn midi_input() -> Result<MidiInput, MidiError> {
    let mut input = MidiInput::new(CLIENT_NAME).map_err(|e| MidiError::Init(e.to_string()))?;
    input.ignore(Ignore::All);
    Ok(input)
}

/// Lista los puertos MIDI de entrada.
///
/// # Errors
/// [`MidiError::Init`] si el subsistema MIDI no está disponible.
pub fn list_midi_ports() -> Result<Vec<String>, MidiError> {
    let input = midi_input()?;
    Ok(input
        .ports()
        .iter()
        .filter_map(|p| input.port_name(p).ok())
        .collect())
}

/// Conecta al primer puerto cuyo nombre contenga `filter` (o al primero si no hay filtro).
/// Los eventos se envían a `producer` desde el hilo de `midir`.
///
/// # Errors
/// [`MidiError`] si no hay puertos, ninguno coincide o la conexión falla.
pub fn connect_midi(
    filter: Option<&str>,
    producer: EventProducer,
) -> Result<MidiConnection, MidiError> {
    let input = midi_input()?;
    let ports = input.ports();
    if ports.is_empty() {
        return Err(MidiError::NoPorts);
    }
    let (port, name) = ports
        .iter()
        .filter_map(|p| input.port_name(p).ok().map(|n| (p, n)))
        .find(|(_, name)| filter.is_none_or(|f| name.contains(f)))
        .ok_or_else(|| MidiError::PortNotFound(filter.unwrap_or_default().to_owned()))?;
    let connection = input
        .connect(
            port,
            "sinte-in",
            |_timestamp, message, producer: &mut EventProducer| {
                if let Some(event) = parse_midi(message) {
                    // Si la cola está llena el descarte queda contado en las métricas.
                    let _ = producer.send(event);
                }
            },
            producer,
        )
        .map_err(|e| MidiError::Connect(e.to_string()))?;
    Ok(MidiConnection {
        _connection: connection,
        port: name,
    })
}
