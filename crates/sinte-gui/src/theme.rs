//! Tokens de diseño del panel (spec 007): una sola paleta oscura, un acento por módulo y
//! contraste verificado por tests (WCAG 2.1: texto ≥ 4,5:1; elementos gráficos ≥ 3:1).
//!
//! Ningún otro módulo define colores: todo color de la GUI es un token de aquí.

use egui::{Color32, Context, Stroke, Visuals};

/// Fondo de la ventana.
pub const BG: Color32 = Color32::from_rgb(16, 18, 23);
/// Fondo de un módulo.
pub const PANEL: Color32 = Color32::from_rgb(27, 31, 39);
/// Fondo de la cabecera.
pub const PANEL_HEADER: Color32 = Color32::from_rgb(35, 40, 50);
/// Borde de módulos y gráficos.
pub const BORDER: Color32 = Color32::from_rgb(52, 59, 72);
/// Fondo de los gráficos (curvas, medidor).
pub const DISPLAY_BG: Color32 = Color32::from_rgb(13, 15, 19);
/// Rejilla de los gráficos.
pub const DISPLAY_GRID: Color32 = Color32::from_rgb(38, 44, 54);

/// Texto principal (valores, títulos).
pub const TEXT: Color32 = Color32::from_rgb(230, 233, 238);
/// Texto secundario (etiquetas).
pub const TEXT_DIM: Color32 = Color32::from_rgb(154, 163, 178);
/// Texto sobre un color de acento.
pub const TEXT_ON_ACCENT: Color32 = Color32::from_rgb(18, 20, 24);

/// Botón / segmento en reposo.
pub const CONTROL: Color32 = Color32::from_rgb(44, 50, 62);
/// Botón / segmento bajo el puntero.
pub const CONTROL_HOVER: Color32 = Color32::from_rgb(58, 66, 81);
/// Cuerpo de una perilla.
pub const KNOB_BODY: Color32 = Color32::from_rgb(52, 59, 72);
/// Aro de una perilla.
pub const KNOB_RIM: Color32 = Color32::from_rgb(86, 96, 114);
/// Pista (recorrido vacío) del arco de una perilla y del medidor.
pub const TRACK: Color32 = Color32::from_rgb(58, 66, 81);

/// Acento del oscilador.
pub const ACCENT_OSC: Color32 = Color32::from_rgb(242, 169, 59);
/// Acento del filtro y su envolvente.
pub const ACCENT_FILTER: Color32 = Color32::from_rgb(104, 211, 145);
/// Acento del amplificador (salida y AMP ENV).
pub const ACCENT_AMP: Color32 = Color32::from_rgb(240, 128, 98);
/// Acento del LFO.
pub const ACCENT_LFO: Color32 = Color32::from_rgb(92, 200, 240);
/// Acento de los efectos.
pub const ACCENT_FX: Color32 = Color32::from_rgb(178, 148, 245);

/// Acento de cada pista de la caja de ritmos (spec 009), en el orden de `Track::ALL`:
/// reutiliza los acentos del tema, sin colores nuevos.
pub const DRUM_TRACK_ACCENTS: [Color32; 8] = [
    ACCENT_AMP,
    ACCENT_OSC,
    ACCENT_FX,
    ACCENT_LFO,
    ACCENT_LFO,
    ACCENT_FILTER,
    ACCENT_FILTER,
    ACCENT_OSC,
];

/// Estado correcto (LED, medidor).
pub const OK: Color32 = Color32::from_rgb(104, 211, 145);
/// Aviso (xruns, medidor cerca del tope).
pub const WARN: Color32 = Color32::from_rgb(242, 169, 59);
/// Error (sin audio, medidor al tope).
pub const ERROR: Color32 = Color32::from_rgb(240, 96, 96);
/// LED apagado.
pub const LED_OFF: Color32 = Color32::from_rgb(70, 78, 92);

/// Tecla blanca.
pub const KEY_WHITE: Color32 = Color32::from_rgb(232, 235, 240);
/// Borde de las teclas blancas.
pub const KEY_WHITE_EDGE: Color32 = Color32::from_rgb(150, 158, 172);
/// Tecla negra.
pub const KEY_BLACK: Color32 = Color32::from_rgb(24, 27, 33);
/// Texto sobre las teclas blancas.
pub const KEY_LABEL: Color32 = Color32::from_rgb(70, 78, 92);

/// Tamaño del título de un módulo.
pub const FONT_TITLE: f32 = 11.5;
/// Tamaño de las etiquetas de los controles.
pub const FONT_LABEL: f32 = 11.0;
/// Tamaño de los valores y textos auxiliares.
pub const FONT_VALUE: f32 = 10.5;
/// Tamaño de las anotaciones de los gráficos.
pub const FONT_SMALL: f32 = 9.0;

/// Radio de las esquinas de un módulo.
pub const RADIUS_PANEL: f32 = 6.0;
/// Radio de las esquinas de botones y gráficos.
pub const RADIUS_CONTROL: f32 = 4.0;

/// Fondo de la vista de forma de onda del sampler (spec 014).
pub const WAVE_BG: Color32 = CONTROL;
/// Opacidad (0–255) del tramo de loop sombreado en la vista de forma de onda.
pub const WAVE_LOOP_ALPHA: u8 = 56;
/// Grosor de las marcas de la vista de forma de onda (diseño).
pub const WAVE_MARK_W: f32 = 1.5;

/// Luminancia relativa WCAG de un color opaco.
pub fn relative_luminance(color: Color32) -> f32 {
    let channel = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

/// Relación de contraste WCAG (1..=21) entre dos colores opacos.
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Aplica la paleta a los widgets nativos de egui (desplegable y campo de texto de presets).
pub fn apply(ctx: &Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL_HEADER;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.extreme_bg_color = DISPLAY_BG;
    visuals.selection.bg_fill = ACCENT_OSC;
    visuals.selection.stroke = Stroke::new(1.0, TEXT_ON_ACCENT);
    for (widget, fill, text) in [
        (&mut visuals.widgets.noninteractive, PANEL_HEADER, TEXT_DIM),
        (&mut visuals.widgets.inactive, CONTROL, TEXT),
        (&mut visuals.widgets.hovered, CONTROL_HOVER, TEXT),
        (&mut visuals.widgets.active, CONTROL_HOVER, TEXT),
        (&mut visuals.widgets.open, CONTROL_HOVER, TEXT),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1.0, BORDER);
        widget.fg_stroke = Stroke::new(1.0, text);
    }
    ctx.set_visuals(visuals);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contraste mínimo de texto (WCAG 2.1 AA, 1.4.3).
    const TEXT_MIN: f32 = 4.5;
    /// Contraste mínimo de elementos gráficos (WCAG 2.1 AA, 1.4.11).
    const GRAPHIC_MIN: f32 = 3.0;
    const ACCENTS: [Color32; 5] = [ACCENT_OSC, ACCENT_FILTER, ACCENT_AMP, ACCENT_LFO, ACCENT_FX];

    #[test]
    fn contrast_ratio_matches_wcag_reference_values() {
        assert!((contrast_ratio(Color32::WHITE, Color32::BLACK) - 21.0).abs() < 0.01);
        assert!((contrast_ratio(BG, BG) - 1.0).abs() < 1e-6);
        // Simétrica.
        assert!((contrast_ratio(TEXT, PANEL) - contrast_ratio(PANEL, TEXT)).abs() < 1e-6);
    }

    #[test]
    fn text_is_readable_on_every_surface() {
        for surface in [BG, PANEL, PANEL_HEADER, DISPLAY_BG, CONTROL] {
            for text in [TEXT, TEXT_DIM] {
                let ratio = contrast_ratio(text, surface);
                assert!(ratio >= TEXT_MIN, "{text:?} sobre {surface:?}: {ratio:.2}");
            }
        }
        assert!(contrast_ratio(TEXT, CONTROL_HOVER) >= TEXT_MIN);
        assert!(contrast_ratio(KEY_LABEL, KEY_WHITE) >= TEXT_MIN);
        assert!(contrast_ratio(TEXT_DIM, KEY_BLACK) >= TEXT_MIN);
    }

    #[test]
    fn accents_work_as_fill_and_as_graphics() {
        for accent in ACCENTS {
            let as_text_bg = contrast_ratio(TEXT_ON_ACCENT, accent);
            assert!(
                as_text_bg >= TEXT_MIN,
                "texto sobre {accent:?}: {as_text_bg:.2}"
            );
            for surface in [PANEL, DISPLAY_BG, TRACK] {
                let ratio = contrast_ratio(accent, surface);
                assert!(
                    ratio >= GRAPHIC_MIN,
                    "{accent:?} sobre {surface:?}: {ratio:.2}"
                );
            }
        }
        // Marcas de la vista de forma de onda del sampler (spec 014).
        for accent in ACCENTS {
            assert!(contrast_ratio(accent, WAVE_BG) >= GRAPHIC_MIN, "{accent:?}");
        }
        assert!(contrast_ratio(TEXT_DIM, WAVE_BG) >= GRAPHIC_MIN);
        for state in [OK, WARN, ERROR] {
            assert!(contrast_ratio(state, PANEL_HEADER) >= GRAPHIC_MIN);
        }
        assert!(contrast_ratio(TEXT_ON_ACCENT, KEY_WHITE) >= TEXT_MIN);
    }
}
