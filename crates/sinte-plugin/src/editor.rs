//! Editor: el panel de `sinte-gui` incrustado en la ventana que pone el DAW
//! (`baseview` + `egui-baseview`). Solo se usa desde el hilo principal.

use crate::plugin::SinteMainThread;
use clack_extensions::gui::{GuiApiType, GuiConfiguration, GuiSize};
use egui_baseview::Frame;
use egui_baseview::baseview::dpi::{LogicalSize, PhysicalSize, Size};
use egui_baseview::baseview::{self, HandlerError};
use sinte_gui::layout::{CANVAS_H, CANVAS_W};
use sinte_gui::{GuiContext, SinteApp, theme};
use std::cell::RefCell;

/// Ancho base del editor de Sinte en píxeles lógicos (el lienzo de diseño del panel).
const BASE_WIDTH: u32 = 960;
/// Alto base del editor de Sinte en píxeles lógicos.
const BASE_HEIGHT: u32 = 668;
#[allow(clippy::float_cmp, clippy::cast_precision_loss)]
const _: () = assert!(BASE_WIDTH as f32 == CANVAS_W && BASE_HEIGHT as f32 == CANVAS_H);
/// Tamaño base del editor de Sinte.
pub const SINTE_BASE: GuiSize = GuiSize {
    width: BASE_WIDTH,
    height: BASE_HEIGHT,
};
/// Escala mínima respecto al tamaño base.
const MIN_SCALE: f64 = 0.6;
/// Escala máxima respecto al tamaño base.
const MAX_SCALE: f64 = 4.0;
/// Rótulo de audio y MIDI en la cabecera: el DAW es el dispositivo.
pub(crate) const HOST_LABEL: &str = "DAW";

/// Píxeles (enteros) a partir de un tamaño real, saturando. Único cast del editor.
fn to_pixels(value: f64) -> u32 {
    if !value.is_finite() {
        return 0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let pixels = value.round().clamp(0.0, f64::from(u32::MAX)) as u32;
    pixels
}

/// Tamaño base `base` a la escala `scale`.
pub fn scaled_size_for(base: GuiSize, scale: f64) -> GuiSize {
    GuiSize {
        width: to_pixels(f64::from(base.width) * scale),
        height: to_pixels(f64::from(base.height) * scale),
    }
}

/// Tamaño del editor de Sinte a la escala `scale`.
#[cfg(test)]
fn scaled_size(scale: f64) -> GuiSize {
    scaled_size_for(SINTE_BASE, scale)
}

/// Tamaño más grande con la proporción de `base` que cabe en `requested`, dentro de los
/// límites de escala (`unit` = píxeles por unidad lógica).
pub fn fit_size_for(base: GuiSize, requested: GuiSize, unit: f64) -> GuiSize {
    let by_width = f64::from(requested.width) / f64::from(base.width);
    let by_height = f64::from(requested.height) / f64::from(base.height);
    let unit = if unit.is_finite() && unit > 0.0 {
        unit
    } else {
        1.0
    };
    scaled_size_for(
        base,
        by_width
            .min(by_height)
            .clamp(MIN_SCALE * unit, MAX_SCALE * unit),
    )
}

/// [`fit_size_for`] con el tamaño base de Sinte.
pub fn fit_size(requested: GuiSize, unit: f64) -> GuiSize {
    fit_size_for(SINTE_BASE, requested, unit)
}

/// Panel que se incrusta en el editor (Sinte o la caja de ritmos).
pub trait EditorPanel {
    /// Dibuja un frame.
    fn show(&mut self, ui: &mut egui::Ui);
    /// Suelta lo que el panel mantiene sonando (se llama al cerrar el editor).
    fn close(&mut self);
}

impl EditorPanel for SinteApp {
    fn show(&mut self, ui: &mut egui::Ui) {
        Self::show(self, ui);
    }

    fn close(&mut self) {
        self.release_all_notes();
    }
}

/// Aplicación de `egui-baseview` que envuelve el panel.
struct EditorApp {
    panel: Box<dyn EditorPanel + Send>,
}

impl egui_baseview::App for EditorApp {
    fn build(&mut self, egui_ctx: egui::Context, _frame: &mut Frame) -> Result<(), HandlerError> {
        theme::apply(&egui_ctx);
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        self.panel.show(ui);
    }
}

impl Drop for EditorApp {
    fn drop(&mut self) {
        self.panel.close();
    }
}

/// Estado de la ventana del editor.
pub struct Editor {
    window: Option<baseview::Window>,
    scale: f64,
    logical: bool,
    size: GuiSize,
    base: GuiSize,
}

impl Default for Editor {
    fn default() -> Self {
        Self::with_base(SINTE_BASE)
    }
}

impl std::fmt::Debug for Editor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Editor")
            .field("open", &self.window.is_some())
            .field("scale", &self.scale)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl Editor {
    /// Editor cerrado con tamaño base `base`.
    pub fn with_base(base: GuiSize) -> Self {
        Self {
            window: None,
            scale: 1.0,
            logical: false,
            size: scaled_size_for(base, 1.0),
            base,
        }
    }

    fn unit(&self) -> f64 {
        if self.logical { 1.0 } else { self.scale }
    }

    fn window_size(&self) -> Size {
        let (width, height) = (self.size.width, self.size.height);
        if self.logical {
            Size::Logical(LogicalSize::new(f64::from(width), f64::from(height)))
        } else {
            Size::Physical(PhysicalSize::new(width, height))
        }
    }
}

/// API de ventanas de la plataforma (incrustada, nunca flotante).
fn platform_api() -> Option<GuiConfiguration<'static>> {
    Some(GuiConfiguration {
        api_type: GuiApiType::default_for_current_platform()?,
        is_floating: false,
    })
}

/// Lo que cada plugin aporta a su editor.
pub trait EditorHost {
    /// Ventana del editor.
    fn editor(&self) -> &RefCell<Editor>;
    /// Título de la ventana.
    fn title(&self) -> &'static str;
    /// Crea el panel (cada vez que se abre la ventana).
    fn make_panel(&self) -> Box<dyn EditorPanel + Send>;
    /// Cierra los gestos de edición abiertos (la ventana se cerró).
    fn end_edits(&self);
}

/// Implementación común de la extensión `gui` de CLAP.
pub mod gui {
    use super::{EditorApp, EditorHost, fit_size_for, platform_api, scaled_size_for};
    use clack_extensions::gui::{
        AspectRatioStrategy, GuiConfiguration, GuiResizeHints, GuiSize, Window,
    };
    use clack_plugin::prelude::PluginError;
    use egui_baseview::{EguiWindow, EguiWindowSettings};

    /// ¿API soportada?
    pub fn is_api_supported(configuration: GuiConfiguration) -> bool {
        platform_api() == Some(configuration)
    }

    /// API preferida.
    pub fn preferred_api() -> Option<GuiConfiguration<'static>> {
        platform_api()
    }

    /// Crea el editor (sin ventana todavía).
    ///
    /// # Errors
    /// Si la API de ventanas no está soportada.
    pub fn create(
        host: &impl EditorHost,
        configuration: GuiConfiguration,
    ) -> Result<(), PluginError> {
        if !is_api_supported(configuration) {
            return Err(PluginError::Message("API de ventanas no soportada"));
        }
        let mut editor = host.editor().borrow_mut();
        editor.logical = configuration.api_type.uses_logical_size();
        editor.size = scaled_size_for(editor.base, editor.unit());
        Ok(())
    }

    /// Destruye la ventana.
    pub fn destroy(host: &impl EditorHost) {
        host.editor().borrow_mut().window = None;
        host.end_edits();
    }

    /// Escala de pantalla.
    ///
    /// # Errors
    /// Si el factor no es válido.
    pub fn set_scale(host: &impl EditorHost, scale: f64) -> Result<(), PluginError> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(PluginError::Message("factor de escala no válido"));
        }
        let mut editor = host.editor().borrow_mut();
        editor.scale = scale;
        editor.size = scaled_size_for(editor.base, editor.unit());
        Ok(())
    }

    /// Tamaño actual.
    pub fn size(host: &impl EditorHost) -> GuiSize {
        host.editor().borrow().size
    }

    /// Pistas de redimensionado: se conserva la proporción del lienzo.
    pub fn resize_hints(host: &impl EditorHost) -> GuiResizeHints {
        let base = host.editor().borrow().base;
        GuiResizeHints {
            can_resize_horizontally: true,
            can_resize_vertically: true,
            strategy: AspectRatioStrategy::Preserve {
                width: base.width,
                height: base.height,
            },
        }
    }

    /// Tamaño ajustado a la proporción y a los límites.
    pub fn adjust_size(host: &impl EditorHost, size: GuiSize) -> GuiSize {
        let editor = host.editor().borrow();
        fit_size_for(editor.base, size, editor.unit())
    }

    /// Cambia el tamaño.
    ///
    /// # Errors
    /// Si la ventana no se puede redimensionar.
    pub fn set_size(host: &impl EditorHost, size: GuiSize) -> Result<(), PluginError> {
        let mut editor = host.editor().borrow_mut();
        editor.size = fit_size_for(editor.base, size, editor.unit());
        if let Some(window) = &editor.window {
            window
                .resize(editor.window_size())
                .map_err(|_| PluginError::Message("no se pudo redimensionar el editor"))?;
        }
        Ok(())
    }

    /// Abre la ventana dentro de la del anfitrión.
    ///
    /// # Errors
    /// Si no se puede crear la ventana.
    pub fn set_parent(host: &impl EditorHost, window: Window) -> Result<(), PluginError> {
        let mut editor = host.editor().borrow_mut();
        let settings = EguiWindowSettings::new()
            .with_title(host.title())
            .with_size(editor.window_size())
            .with_fallback_scale_factor(editor.scale)
            .with_parent(&window);
        let app = EditorApp {
            panel: host.make_panel(),
        };
        editor.window = Some(
            EguiWindow::create(settings, app)
                .map_err(|_| PluginError::Message("no se pudo abrir el editor"))?,
        );
        Ok(())
    }

    /// Muestra la ventana.
    ///
    /// # Errors
    /// Si la ventana no se puede mostrar.
    pub fn show(host: &impl EditorHost) -> Result<(), PluginError> {
        match &host.editor().borrow().window {
            Some(window) => window
                .show()
                .map_err(|_| PluginError::Message("no se pudo mostrar el editor")),
            None => Ok(()),
        }
    }

    /// Oculta la ventana.
    ///
    /// # Errors
    /// Si la ventana no se puede ocultar.
    pub fn hide(host: &impl EditorHost) -> Result<(), PluginError> {
        match &host.editor().borrow().window {
            Some(window) => window
                .hide()
                .map_err(|_| PluginError::Message("no se pudo ocultar el editor")),
            None => Ok(()),
        }
    }
}

/// Implementa `PluginGuiImpl` delegando en [`gui`] (un tipo que implemente [`EditorHost`]).
#[macro_export]
macro_rules! impl_plugin_gui {
    ($ty:ty) => {
        impl clack_extensions::gui::PluginGuiImpl for $ty {
            fn is_api_supported(
                &self,
                configuration: clack_extensions::gui::GuiConfiguration,
            ) -> bool {
                $crate::editor::gui::is_api_supported(configuration)
            }

            fn get_preferred_api(&self) -> Option<clack_extensions::gui::GuiConfiguration<'_>> {
                $crate::editor::gui::preferred_api()
            }

            fn create(
                &self,
                configuration: clack_extensions::gui::GuiConfiguration,
            ) -> Result<(), clack_plugin::prelude::PluginError> {
                $crate::editor::gui::create(self, configuration)
            }

            fn destroy(&self) {
                $crate::editor::gui::destroy(self);
            }

            fn set_scale(&self, scale: f64) -> Result<(), clack_plugin::prelude::PluginError> {
                $crate::editor::gui::set_scale(self, scale)
            }

            fn get_size(&self) -> Option<clack_extensions::gui::GuiSize> {
                Some($crate::editor::gui::size(self))
            }

            fn can_resize(&self) -> bool {
                true
            }

            fn get_resize_hints(&self) -> Option<clack_extensions::gui::GuiResizeHints> {
                Some($crate::editor::gui::resize_hints(self))
            }

            fn adjust_size(
                &self,
                size: clack_extensions::gui::GuiSize,
            ) -> Option<clack_extensions::gui::GuiSize> {
                Some($crate::editor::gui::adjust_size(self, size))
            }

            fn set_size(
                &self,
                size: clack_extensions::gui::GuiSize,
            ) -> Result<(), clack_plugin::prelude::PluginError> {
                $crate::editor::gui::set_size(self, size)
            }

            fn set_parent(
                &self,
                window: clack_extensions::gui::Window,
            ) -> Result<(), clack_plugin::prelude::PluginError> {
                $crate::editor::gui::set_parent(self, window)
            }

            fn set_transient(
                &self,
                _window: clack_extensions::gui::Window,
            ) -> Result<(), clack_plugin::prelude::PluginError> {
                Err(clack_plugin::prelude::PluginError::Message(
                    "el editor no admite ventana flotante",
                ))
            }

            fn show(&self) -> Result<(), clack_plugin::prelude::PluginError> {
                $crate::editor::gui::show(self)
            }

            fn hide(&self) -> Result<(), clack_plugin::prelude::PluginError> {
                $crate::editor::gui::hide(self)
            }
        }
    };
}

impl SinteMainThread<'_> {
    /// Dependencias del panel incrustado (las mismas abstracciones que en la aplicación).
    fn gui_context(&self) -> GuiContext {
        GuiContext {
            params: std::sync::Arc::clone(&self.shared.params),
            notes: Box::new(self.shared.panel_notes()),
            metrics: std::sync::Arc::clone(&self.shared.metrics),
            audio_device: Some(HOST_LABEL.to_owned()),
            midi_port: Some(HOST_LABEL.to_owned()),
            screenshot: None,
            presets: sinte_preset::default_dir().map(sinte_preset::PresetLibrary::new),
        }
    }
}

impl EditorHost for SinteMainThread<'_> {
    fn editor(&self) -> &RefCell<Editor> {
        &self.editor
    }

    fn title(&self) -> &'static str {
        crate::PLUGIN_NAME
    }

    fn make_panel(&self) -> Box<dyn EditorPanel + Send> {
        Box::new(SinteApp::new(self.gui_context()))
    }

    fn end_edits(&self) {
        self.shared.params.end_all_edits();
    }
}

impl_plugin_gui!(SinteMainThread<'_>);

#[cfg(test)]
mod tests {
    use super::*;

    fn size(width: u32, height: u32) -> GuiSize {
        GuiSize { width, height }
    }

    #[test]
    fn default_size_is_the_design_canvas() {
        assert_eq!(Editor::default().size, size(960, 668));
        assert_eq!(scaled_size(2.0), size(1920, 1336));
    }

    #[test]
    fn resize_keeps_the_aspect_ratio() {
        assert_eq!(fit_size(size(960, 668), 1.0), size(960, 668));
        assert_eq!(fit_size(size(1920, 5000), 1.0), size(1920, 1336));
        assert_eq!(fit_size(size(5000, 1336), 1.0), size(1920, 1336));
    }

    #[test]
    fn resize_respects_the_scale_limits() {
        assert_eq!(fit_size(size(10, 10), 1.0), size(576, 401));
        assert_eq!(fit_size(size(100_000, 100_000), 1.0), size(3840, 2672));
        // En pantallas de alta densidad los límites se miden en píxeles físicos.
        assert_eq!(fit_size(size(10, 10), 2.0), size(1152, 802));
        assert_eq!(fit_size(size(0, 0), f64::NAN), size(576, 401));
    }
}
