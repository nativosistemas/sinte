//! Transporte CLAP → [`HostTransport`] saneado (FR-916, research R5).

use clack_plugin::events::event_types::{TransportEvent, TransportFlags};
use sinte_core::drums::HostTransport;

/// Transporte del anfitrión, si informa de tempo y de posición en negras. Sin esos datos la
/// caja usa su propio reloj (FR-916, Historia 5 escenario 7).
pub fn host_transport(event: Option<&TransportEvent>) -> Option<HostTransport> {
    let event = event?;
    let needed = TransportFlags::HAS_TEMPO | TransportFlags::HAS_BEATS_TIMELINE;
    if !event.flags.contains(needed) {
        return None;
    }
    HostTransport::new(
        event.tempo,
        event.song_pos_beats.to_float(),
        event.bar_start.to_float(),
        event.flags.contains(TransportFlags::IS_PLAYING),
    )
}
