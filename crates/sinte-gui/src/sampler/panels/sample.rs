//! Módulo SAMPLE: botón LOAD, nombre, información, forma de onda y estado de la carga.

use super::Hit;
use crate::layout::Layout;
use crate::layout::sampler::{INFO_POS, LOAD_BUTTON, NAME_POS, SAMPLE, WAVE};
use crate::theme::{ACCENT_LFO, ERROR, FONT_LABEL, FONT_VALUE, TEXT, TEXT_DIM};
use crate::widgets::button::{Button, Glyph};
use crate::widgets::frame;
use crate::widgets::paint::text;
use crate::widgets::wave::{self, WaveMarks};
use egui::{Align2, Painter, Ui};
use sinte_core::sampler::Channels;
use sinte_preset::sampler::loader::{SampleInfo, SampleStatus};

/// Color de acento del módulo.
pub const ACCENT: egui::Color32 = ACCENT_LFO;

/// Aviso cuando no hay sample.
pub const EMPTY_HINT: &str = "Carga un sample: LOAD o arrastra un archivo WAV a la ventana";

/// Información de una línea: «2,35 s · ESTÉREO · 48 kHz».
pub fn info_line(info: &SampleInfo) -> String {
    let channels = match info.channels {
        Channels::Mono => "MONO",
        Channels::Stereo => "ESTÉREO",
    };
    let seconds = format!("{:.2}", info.duration_s).replace('.', ",");
    let khz = f64::from(info.sample_rate_hz) / 1_000.0;
    let rate = format!("{khz:.1}").replace(".0", "").replace('.', ",");
    format!("{seconds} s · {channels} · {rate} kHz")
}

/// Mensaje de error del estado, si hay.
pub fn status_error(status: &SampleStatus) -> Option<String> {
    match status {
        SampleStatus::Failed { reason, .. } => Some(reason.clone()),
        SampleStatus::Missing { name } => Some(format!("No se encuentra el archivo {name}.")),
        _ => None,
    }
}

/// Dibuja el módulo; devuelve `true` si se pulsó LOAD. `extra_error` es un error del propio
/// panel (diálogo o ruta no válida).
pub fn show(
    ui: &Ui,
    layout: &Layout,
    status: &SampleStatus,
    current: Option<&SampleInfo>,
    marks: WaveMarks,
    extra_error: Option<&str>,
) -> bool {
    let painter = ui.painter();
    frame::module(painter, layout, SAMPLE, Some("SAMPLE"), ACCENT);
    let loading = matches!(status, SampleStatus::Loading);
    let label = if loading { "…" } else { "LOAD" };
    let clicked = Button::new("load", LOAD_BUTTON, Glyph::Text(label)).show(ui, layout);
    let painter = ui.painter();
    show_sample(ui.painter(), layout, current, marks);
    let error = extra_error
        .map(str::to_owned)
        .or_else(|| status_error(status));
    if let Some(error) = error {
        let pos = (WAVE.x + 8.0, WAVE.bottom() - 10.0);
        text(
            painter,
            layout,
            pos,
            Align2::LEFT_CENTER,
            error,
            FONT_VALUE,
            ERROR,
        );
    }
    clicked
}

/// Nombre, información y forma de onda (o el aviso si no hay sample).
fn show_sample(painter: &Painter, layout: &Layout, current: Option<&SampleInfo>, marks: WaveMarks) {
    if let Some(info) = current {
        text(
            painter,
            layout,
            NAME_POS,
            Align2::LEFT_CENTER,
            &info.display_name,
            FONT_LABEL,
            TEXT,
        );
        text(
            painter,
            layout,
            INFO_POS,
            Align2::RIGHT_CENTER,
            info_line(info),
            FONT_VALUE,
            TEXT_DIM,
        );
        wave::show(
            painter,
            layout,
            WAVE,
            &info.overview.points,
            Some(marks),
            ACCENT,
        );
    } else {
        wave::show(painter, layout, WAVE, &[], None, ACCENT);
        let (cx, cy) = WAVE.center();
        text(
            painter,
            layout,
            (cx, cy),
            Align2::CENTER_CENTER,
            EMPTY_HINT,
            FONT_LABEL,
            TEXT_DIM,
        );
    }
}

/// Zonas interactivas del módulo.
pub fn hit_rects() -> Vec<Hit> {
    vec![("load", LOAD_BUTTON)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_preset::sampler::loader::SampleRef;
    use sinte_preset::sampler::overview::SampleOverview;

    fn info(seconds: f64, channels: Channels, rate: u32) -> SampleInfo {
        SampleInfo {
            id: 1,
            source: SampleRef::None,
            display_name: "x.wav".into(),
            frames: 1,
            duration_s: seconds,
            channels,
            sample_rate_hz: rate,
            overview: SampleOverview::default(),
        }
    }

    #[test]
    fn info_line_is_in_spanish() {
        assert_eq!(
            info_line(&info(2.345, Channels::Stereo, 48_000)),
            "2,35 s · ESTÉREO · 48 kHz"
        );
        assert_eq!(
            info_line(&info(0.5, Channels::Mono, 44_100)),
            "0,50 s · MONO · 44,1 kHz"
        );
    }

    #[test]
    fn errors_come_from_the_status() {
        assert_eq!(status_error(&SampleStatus::Empty), None);
        assert_eq!(status_error(&SampleStatus::Loading), None);
        let failed = SampleStatus::Failed {
            name: "a.wav".into(),
            reason: "a.wav no es un archivo WAV.".into(),
        };
        assert_eq!(
            status_error(&failed).unwrap(),
            "a.wav no es un archivo WAV."
        );
        // Una carga válida posterior quita el mensaje.
        let ready = SampleStatus::Ready(info(1.0, Channels::Mono, 48_000));
        assert_eq!(status_error(&ready), None);
        let missing = SampleStatus::Missing {
            name: "a.wav".into(),
        };
        assert_eq!(
            status_error(&missing).unwrap(),
            "No se encuentra el archivo a.wav."
        );
    }
}
