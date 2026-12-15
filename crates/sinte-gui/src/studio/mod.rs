//! Estudio «Sinte Studio» (spec 010): transporte, pistas con línea de tiempo, mezclador y vista
//! EDIT con el panel de cada instrumento. Mismo tema, rejilla, widgets e interacción (Principio IX).

pub mod app;
pub mod keys;
pub mod panels;
pub mod project_bar;
pub mod session;

pub use app::{
    BrowserFilesFactory, Exporter, SharedSink, StudioApp, StudioContext, StudioLibraries,
};

/// Título de la ventana.
pub const WINDOW_TITLE: &str = "Sinte Studio";

/// Escala mínima de la ventana respecto al lienzo de diseño.
/// Identificador de la aplicación para el gestor de ventanas (lanzador `sinte-studio.desktop`).
pub const APP_ID: &str = "sinte-studio";

/// Icono de la ventana (PNG de 256 px).
#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]
const WINDOW_ICON_PNG: &[u8] = include_bytes!("../../../../assets/icons/sinte-studio-256.png");

#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]
const MIN_WINDOW_SCALE: f32 = 0.6;

/// Abre la ventana del estudio y bloquea hasta que se cierra.
///
/// # Errors
/// Error de `eframe` si no se puede crear la ventana (sin pantalla, sin OpenGL…).
#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]
pub fn run(context: StudioContext) -> Result<(), eframe::Error> {
    use crate::layout::studio::{CANVAS_H, CANVAS_W};
    let viewport = egui::ViewportBuilder::default()
        .with_title(WINDOW_TITLE)
        .with_app_id(APP_ID)
        .with_icon(crate::window_icon(WINDOW_ICON_PNG))
        .with_inner_size([CANVAS_W, CANVAS_H])
        .with_min_inner_size([CANVAS_W * MIN_WINDOW_SCALE, CANVAS_H * MIN_WINDOW_SCALE]);
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(|cc| {
            crate::theme::apply(&cc.egui_ctx);
            Ok(Box::new(StudioApp::new(context)))
        }),
    )
}
