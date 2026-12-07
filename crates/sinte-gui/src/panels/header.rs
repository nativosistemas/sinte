//! Cabecera: marca, estado del audio y del MIDI y salud del motor (carga DSP, xruns).
//! La barra de presets ([`crate::preset_bar`]) se dibuja encima, en su hueco.

use crate::layout::{CANVAS_W, DesignRect, HEADER, HEADER_H, Layout, MARGIN};
use crate::theme::{
    ACCENT_OSC, BORDER, ERROR, FONT_VALUE, LED_OFF, OK, PANEL_HEADER, TEXT, TEXT_DIM, WARN,
};
use crate::widgets::paint::text;
use egui::{Align2, Color32, Painter, Stroke};
use sinte_core::{MetricsSnapshot, StreamState};

/// Borde izquierdo del bloque de estado (diseño).
const STATUS_X: f32 = 500.0;
/// Línea superior de la cabecera (centro del texto, diseño).
const LINE_1: f32 = 17.0;
/// Línea inferior de la cabecera (centro del texto, diseño).
const LINE_2: f32 = 32.0;
/// Caracteres máximos de un nombre de dispositivo o puerto.
const MAX_NAME_CHARS: usize = 44;
/// Carga DSP (‰) a partir de la cual se avisa (misma cota que el monitor: 80 %).
const LOAD_WARN_PERMILLE: u32 = 800;

/// Datos que muestra la cabecera.
#[derive(Debug, Clone, Copy)]
pub struct Status<'a> {
    /// Descripción del dispositivo de audio, si hay.
    pub audio_device: Option<&'a str>,
    /// Estado del stream.
    pub stream: StreamState,
    /// Puerto MIDI conectado, si hay.
    pub midi_port: Option<&'a str>,
    /// Métricas del motor.
    pub metrics: MetricsSnapshot,
}

/// Limpia un nombre externo (dispositivo, puerto MIDI) para mostrarlo: sin caracteres de
/// control y recortado a `max` caracteres con «…».
pub fn display_name(name: &str, max: usize) -> String {
    let clean = name.chars().filter(|c| !c.is_control());
    if clean.clone().count() <= max {
        clean.collect()
    } else {
        let mut cut: String = clean.take(max.saturating_sub(1)).collect();
        cut.push('…');
        cut
    }
}

/// Texto y color del LED de la línea de audio.
pub fn audio_line(device: Option<&str>, stream: StreamState) -> (String, Color32) {
    match (device, stream) {
        (Some(device), StreamState::Running) => (display_name(device, MAX_NAME_CHARS), OK),
        (Some(_), StreamState::Failed) => ("dispositivo perdido".to_owned(), ERROR),
        _ => ("sin audio".to_owned(), ERROR),
    }
}

/// Texto y color del LED de la línea de MIDI.
pub fn midi_line(port: Option<&str>) -> (String, Color32) {
    port.map_or_else(
        || ("sin dispositivo".to_owned(), LED_OFF),
        |port| (display_name(port, MAX_NAME_CHARS), OK),
    )
}

/// Texto de la carga DSP (`"DSP 2.8 %"`).
pub fn load_text(load_permille: u32) -> String {
    format!("DSP {:.1} %", f64::from(load_permille) / 10.0)
}

/// Marca de la cabecera: nombre y apellido con su color.
#[derive(Debug, Clone, Copy)]
pub struct Brand {
    /// Nombre («SINTE»).
    pub name: &'static str,
    /// Apellido («OSC», «DRUMS»).
    pub product: &'static str,
    /// Color del apellido.
    pub color: Color32,
}

/// Marca de Sinte.
pub const SINTE_OSC: Brand = Brand {
    name: "SINTE",
    product: "OSC",
    color: ACCENT_OSC,
};

/// Dibuja la cabecera de Sinte.
pub fn show(painter: &Painter, layout: &Layout, status: &Status<'_>) {
    show_with(painter, layout, status, SINTE_OSC, CANVAS_W);
}

/// Dibuja una cabecera de ancho `width` con la marca `brand` (Sinte Drums usa la misma).
pub fn show_with(
    painter: &Painter,
    layout: &Layout,
    status: &Status<'_>,
    brand: Brand,
    width: f32,
) {
    show_at(painter, layout, status, brand, width, STATUS_X);
}

/// Como [`show_with`], con el bloque de estado en `status_x` (el estudio, spec 010, lo desplaza
/// para dejar sitio a su barra de proyecto).
pub fn show_at(
    painter: &Painter,
    layout: &Layout,
    status: &Status<'_>,
    brand: Brand,
    width: f32,
    status_x: f32,
) {
    let header = DesignRect::new(HEADER.x, HEADER.y, width, HEADER.h);
    painter.rect_filled(header.to_screen(layout), 0.0, PANEL_HEADER);
    painter.line_segment(
        [layout.pos(0.0, HEADER_H), layout.pos(width, HEADER_H)],
        Stroke::new(layout.len(1.0), BORDER),
    );
    paint_brand(painter, layout, brand);
    let (audio, audio_led) = audio_line(status.audio_device, status.stream);
    let (midi, midi_led) = midi_line(status.midi_port);
    for (y, tag, value, led) in [
        (LINE_1, "AUDIO", audio, audio_led),
        (LINE_2, "MIDI", midi, midi_led),
    ] {
        painter.circle_filled(layout.pos(status_x, y), layout.len(3.5), led);
        let left = Align2::LEFT_CENTER;
        text(
            painter,
            layout,
            (status_x + 10.0, y),
            left,
            tag,
            FONT_VALUE,
            TEXT_DIM,
        );
        text(
            painter,
            layout,
            (status_x + 50.0, y),
            left,
            value,
            FONT_VALUE,
            TEXT,
        );
    }
    paint_health(painter, layout, &status.metrics, width);
}

fn paint_brand(painter: &Painter, layout: &Layout, brand: Brand) {
    let cy = HEADER_H / 2.0;
    let left = Align2::LEFT_CENTER;
    text(
        painter,
        layout,
        (MARGIN + 4.0, cy),
        left,
        brand.name,
        19.0,
        TEXT,
    );
    text(
        painter,
        layout,
        (MARGIN + 66.0, cy + 1.0),
        left,
        brand.product,
        12.0,
        brand.color,
    );
}

fn paint_health(painter: &Painter, layout: &Layout, metrics: &MetricsSnapshot, width: f32) {
    let right = Align2::RIGHT_CENTER;
    let x = width - MARGIN - 4.0;
    let load_color = if metrics.load_permille >= LOAD_WARN_PERMILLE {
        WARN
    } else {
        TEXT
    };
    let load = load_text(metrics.load_permille);
    text(
        painter,
        layout,
        (x, LINE_1),
        right,
        load,
        FONT_VALUE,
        load_color,
    );
    let xrun_color = if metrics.stream_errors > 0 {
        WARN
    } else {
        TEXT_DIM
    };
    let xruns = format!("XRUN {}", metrics.stream_errors);
    text(
        painter,
        layout,
        (x, LINE_2),
        right,
        xruns,
        FONT_VALUE,
        xrun_color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_name_truncates_on_char_boundaries_and_strips_control_chars() {
        assert_eq!(display_name("abc", 5), "abc");
        assert_eq!(display_name("áéíóúü", 4), "áéí…");
        assert_eq!(display_name("USB\u{1b}[31m Audio\n", 40), "USB[31m Audio");
        assert_eq!(display_name("", 4), "");
    }

    #[test]
    fn audio_line_reflects_the_stream_state() {
        let running = audio_line(Some("Scarlett · 48000 Hz"), StreamState::Running);
        assert_eq!(running, ("Scarlett · 48000 Hz".to_owned(), OK));
        assert_eq!(audio_line(None, StreamState::Stopped).1, ERROR);
        assert_eq!(audio_line(Some("x"), StreamState::Stopped).0, "sin audio");
        assert_eq!(
            audio_line(Some("x"), StreamState::Failed).0,
            "dispositivo perdido"
        );
    }

    #[test]
    fn midi_and_load_lines() {
        assert_eq!(midi_line(None), ("sin dispositivo".to_owned(), LED_OFF));
        assert_eq!(midi_line(Some("Keystation")).1, OK);
        assert_eq!(load_text(28), "DSP 2.8 %");
        assert_eq!(load_text(1000), "DSP 100.0 %");
    }
}
