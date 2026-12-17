//! Panel de Sinte Voz (spec 022): mismo tema, rejilla, widgets e interacción que Sinte
//! (Principio IX), con su propio lienzo ([`crate::layout::singer`]) y el campo de letra.

pub mod app;
pub mod panels;

pub use app::{LyricState, SingerApp, SingerContext};

/// Título de la ventana.
pub const WINDOW_TITLE: &str = "Sinte Voz";

/// Identificador de la aplicación para el gestor de ventanas.
pub const APP_ID: &str = "sinte-voz";

#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]
const WINDOW_ICON_PNG: &[u8] = include_bytes!("../../../../assets/icons/sinte-voz-256.png");

#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]
const MIN_WINDOW_SCALE: f32 = 0.6;

/// Abre la ventana de la voz y bloquea hasta que se cierra.
///
/// # Errors
/// Error de `eframe` si no se puede crear la ventana (sin pantalla, sin OpenGL…).
#[cfg(all(feature = "standalone", not(target_arch = "wasm32")))]
pub fn run(context: SingerContext) -> Result<(), eframe::Error> {
    use crate::layout::singer::{CANVAS_H, CANVAS_W};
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
            Ok(Box::new(SingerApp::new(context)))
        }),
    )
}
