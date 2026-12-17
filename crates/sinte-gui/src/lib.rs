//! # sinte-gui
//!
//! Panel gráfico de Sinte (spec 007): cabecera con presets y estado, módulos ordenados
//! según el flujo de señal (OSCILLATOR → FILTER → OUTPUT, con sus moduladores debajo),
//! efectos y teclado en pantalla. Un solo tema ([`theme`]), una sola rejilla ([`layout`]) y
//! un solo juego de widgets ([`widgets`]).
//!
//! La GUI solo conoce abstracciones de `sinte-core` (`ParamStore`, `NoteSink`, `EngineMetrics`).
#![forbid(unsafe_code)]

pub mod app;
pub mod drums;
pub mod format;
pub mod hold;
pub mod keyboard;
pub mod layout;
pub mod pad;
pub mod panels;
pub mod play;
pub mod preset_bar;
pub mod sampler;
pub mod screenshot;
pub mod singer;
pub mod studio;
pub mod theme;
pub mod widgets;

pub use app::{GuiContext, SinteApp};

/// Título de la ventana.
pub const WINDOW_TITLE: &str = "Sinte Osc";

/// Identificador de la aplicación para el gestor de ventanas: coincide con el lanzador
/// `sinte-osc.desktop` en Linux, para que el escritorio asocie la ventana a su icono.
pub const APP_ID: &str = "sinte-osc";

/// Icono de la ventana (PNG de 256 px, el mismo que el del lanzador y el del `.exe`).
#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]
const WINDOW_ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/sinte-osc-256.png");

/// Decodifica el icono PNG de una ventana; si no se puede, deja el icono por defecto.
#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]
pub(crate) fn window_icon(png: &[u8]) -> egui::IconData {
    eframe::icon_data::from_png_bytes(png).unwrap_or_default()
}

/// Escala mínima de la ventana respecto al lienzo de diseño (por debajo el texto no se lee).
#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]
const MIN_WINDOW_SCALE: f32 = 0.6;

/// Abre la ventana y bloquea hasta que se cierra.
///
/// # Errors
/// Error de `eframe` si no se puede crear la ventana (sin pantalla, sin OpenGL…).
#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]
pub fn run(context: GuiContext) -> Result<(), eframe::Error> {
    let viewport = egui::ViewportBuilder::default()
        .with_title(WINDOW_TITLE)
        .with_app_id(APP_ID)
        .with_icon(window_icon(WINDOW_ICON_PNG))
        .with_inner_size([layout::CANVAS_W, layout::CANVAS_H])
        .with_min_inner_size([
            layout::CANVAS_W * MIN_WINDOW_SCALE,
            layout::CANVAS_H * MIN_WINDOW_SCALE,
        ]);
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            Ok(Box::new(SinteApp::new(context)))
        }),
    )
}
