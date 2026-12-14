//! Panel de la caja de ritmos «Sinte Drums» (spec 009): mismo tema, rejilla, widgets e
//! interacción que Sinte (Principio IX), con su propio lienzo ([`crate::layout::drums`]).

pub mod app;
pub mod keys;
pub mod panels;

pub use app::{DrumsApp, DrumsContext};

/// Título de la ventana.
pub const WINDOW_TITLE: &str = "Sinte Drums";

/// Escala mínima de la ventana respecto al lienzo de diseño.
/// Identificador de la aplicación para el gestor de ventanas (lanzador `sinte-drums.desktop`).
pub const APP_ID: &str = "sinte-drums";

/// Icono de la ventana (PNG de 256 px).
#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]
const WINDOW_ICON_PNG: &[u8] = include_bytes!("../../../../assets/icons/sinte-drums-256.png");

#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]
const MIN_WINDOW_SCALE: f32 = 0.6;

/// Abre la ventana de la caja y bloquea hasta que se cierra.
///
/// # Errors
/// Error de `eframe` si no se puede crear la ventana (sin pantalla, sin OpenGL…).
#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]
pub fn run(context: DrumsContext) -> Result<(), eframe::Error> {
    use crate::layout::drums::{CANVAS_H, CANVAS_W};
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
            Ok(Box::new(DrumsApp::new(context)))
        }),
    )
}
