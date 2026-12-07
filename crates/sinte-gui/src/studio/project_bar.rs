//! Barra de proyecto en la cabecera (FR-1061): ◀, desplegable de proyectos, ▶, OPEN, NEW, SAVE y
//! EXPORT, con `*` si hay cambios sin guardar y mensajes de estado breves. Devuelve la acción
//! pedida; quien la ejecuta es [`super::app::StudioApp`].

use crate::layout::Layout;
use crate::layout::studio::{
    PROJECT_EXPORT, PROJECT_NAME, PROJECT_NEW, PROJECT_NEXT, PROJECT_OPEN, PROJECT_PREV,
    PROJECT_SAVE,
};
use crate::panels::Hit;
use crate::theme::{BORDER, ERROR, FONT_LABEL, FONT_VALUE, PANEL_HEADER, RADIUS_CONTROL, TEXT};
use crate::widgets::button::{Button, Glyph};
use egui::{
    ComboBox, FontId, Id, Key, LayerId, Order, RichText, Stroke, StrokeKind, TextEdit, Ui, vec2,
};
use sinte_preset::library::MAX_NAME_CHARS;
use sinte_preset::studio::ProjectLibrary;
use sinte_preset::validate_name;

/// Segundos que se muestra un mensaje de estado.
const STATUS_SECONDS: f64 = 4.0;
/// Caracteres máximos del mensaje de estado.
const STATUS_MAX_CHARS: usize = 80;

/// Lo que pide el usuario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectAction {
    /// Abrir el proyecto con ese nombre.
    Open(String),
    /// Proyecto vacío.
    New,
    /// Guardar con ese nombre (validado).
    Save(String),
    /// Exportar a WAV.
    Export,
}

/// Zonas interactivas de la barra.
pub fn hit_rects() -> Vec<Hit> {
    vec![
        ("project_prev", PROJECT_PREV),
        ("project_name", PROJECT_NAME),
        ("project_next", PROJECT_NEXT),
        ("project_open", PROJECT_OPEN),
        ("project_new", PROJECT_NEW),
        ("project_save", PROJECT_SAVE),
        ("project_export", PROJECT_EXPORT),
    ]
}

#[derive(Debug, Clone)]
struct Status {
    text: String,
    error: bool,
    until: f64,
}

/// Barra de proyecto.
#[derive(Debug)]
pub struct ProjectBar {
    library: Option<ProjectLibrary>,
    names: Vec<String>,
    chosen: Option<String>,
    draft: Option<String>,
    focus_draft: bool,
    status: Option<Status>,
}

/// Siguiente nombre al dar `delta` pasos desde `current` (con vuelta).
pub fn step_name(names: &[String], current: Option<&str>, delta: isize) -> Option<String> {
    let count = isize::try_from(names.len()).ok().filter(|c| *c > 0)?;
    let index = current
        .and_then(|c| names.iter().position(|n| n == c))
        .and_then(|i| isize::try_from(i).ok());
    let next = match index {
        Some(i) => (i + delta).rem_euclid(count),
        None if delta < 0 => count - 1,
        None => 0,
    };
    names.get(usize::try_from(next).ok()?).cloned()
}

impl ProjectBar {
    /// Barra sobre la biblioteca dada (`None`: no se puede guardar ni abrir).
    pub fn new(library: Option<ProjectLibrary>) -> Self {
        let mut bar = Self {
            library,
            names: Vec::new(),
            chosen: None,
            draft: None,
            focus_draft: false,
            status: None,
        };
        bar.refresh();
        bar
    }

    /// Biblioteca.
    pub const fn library(&self) -> Option<&ProjectLibrary> {
        self.library.as_ref()
    }

    /// Relee la lista de proyectos.
    pub fn refresh(&mut self) {
        self.names = self
            .library
            .as_ref()
            .and_then(|l| l.list().ok())
            .unwrap_or_default();
    }

    /// Marca `name` como elegido (tras abrir o guardar).
    pub fn choose(&mut self, name: Option<&str>) {
        self.chosen = name.map(str::to_owned);
    }

    /// Muestra un mensaje de estado.
    pub fn report(&mut self, now: f64, text: impl Into<String>, error: bool) {
        self.status = Some(Status {
            text: text.into(),
            error,
            until: now + STATUS_SECONDS,
        });
    }

    /// `true` mientras se escribe un nombre (el teclado no debe tocar notas).
    pub const fn is_editing(&self) -> bool {
        self.draft.is_some()
    }

    /// Dibuja la barra; devuelve la acción pedida, si hay.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        layout: &Layout,
        current: Option<&str>,
        dirty: bool,
        exporting: bool,
    ) -> Option<ProjectAction> {
        let now = ui.input(|i| i.time);
        let action = if self.draft.is_some() {
            self.show_save_form(ui, layout, now)
        } else {
            self.show_browser(ui, layout, current, dirty, exporting)
        };
        self.paint_status(ui, layout, now);
        action
    }

    fn show_browser(
        &mut self,
        ui: &mut Ui,
        layout: &Layout,
        current: Option<&str>,
        dirty: bool,
        exporting: bool,
    ) -> Option<ProjectAction> {
        let has_library = self.library.is_some();
        for (button, delta) in [
            (Button::new("project_prev", PROJECT_PREV, Glyph::Prev), -1),
            (Button::new("project_next", PROJECT_NEXT, Glyph::Next), 1),
        ] {
            if button.show(ui, layout) {
                let from = self.chosen.as_deref().or(current);
                self.chosen = step_name(&self.names, from, delta);
            }
        }
        self.combo(ui, layout, current, dirty);
        let target = self.chosen.clone();
        let open = Button {
            enabled: target.is_some(),
            ..Button::new("project_open", PROJECT_OPEN, Glyph::Text("OPEN"))
        };
        if open.show(ui, layout) {
            return target.map(ProjectAction::Open);
        }
        if Button::new("project_new", PROJECT_NEW, Glyph::Text("NEW")).show(ui, layout) {
            return Some(ProjectAction::New);
        }
        let save = Button {
            enabled: has_library,
            ..Button::new("project_save", PROJECT_SAVE, Glyph::Text("SAVE"))
        };
        if save.show(ui, layout) {
            if let Some(name) = current {
                return Some(ProjectAction::Save(name.to_owned()));
            }
            self.draft = Some(String::new());
            self.focus_draft = true;
        }
        let export = Button {
            enabled: has_library && !exporting,
            ..Button::new("project_export", PROJECT_EXPORT, Glyph::Text("EXPORT"))
        };
        export.show(ui, layout).then_some(ProjectAction::Export)
    }

    fn combo(&mut self, ui: &mut Ui, layout: &Layout, current: Option<&str>, dirty: bool) {
        let shown = self.chosen.as_deref().or(current);
        let mut label = shown.unwrap_or("(sin guardar)").to_owned();
        if dirty && shown == current {
            label.push_str(" *");
        }
        let screen = PROJECT_NAME.to_screen(layout);
        let size = layout.len(FONT_LABEL);
        let mut chosen = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(screen), |ui| {
            ui.spacing_mut().interact_size.y = screen.height();
            ComboBox::from_id_salt("project_combo")
                .width(screen.width())
                .selected_text(RichText::new(label).size(size))
                .show_ui(ui, |ui| {
                    if self.names.is_empty() {
                        ui.label(RichText::new("No hay proyectos guardados").weak());
                    }
                    for name in &self.names {
                        if ui.selectable_label(shown == Some(name), name).clicked() {
                            chosen = Some(name.clone());
                        }
                    }
                });
        });
        if chosen.is_some() {
            self.chosen = chosen;
        }
    }

    fn show_save_form(&mut self, ui: &mut Ui, layout: &Layout, now: f64) -> Option<ProjectAction> {
        let draft = self.draft.as_mut()?;
        let response = ui.put(
            PROJECT_NAME.to_screen(layout),
            TextEdit::singleline(draft)
                .char_limit(MAX_NAME_CHARS)
                .hint_text("nombre del proyecto")
                .font(FontId::proportional(layout.len(FONT_LABEL))),
        );
        if self.focus_draft {
            response.request_focus();
            self.focus_draft = false;
        }
        let enter = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let ok = Button::new("project_ok", PROJECT_NEXT, Glyph::Text("OK")).show(ui, layout);
        let cancel = Button::new("project_cancel", PROJECT_OPEN, Glyph::Close).show(ui, layout)
            || ui.input(|i| i.key_pressed(Key::Escape));
        if enter || ok {
            let name = draft.clone();
            match validate_name(&name) {
                Ok(valid) => {
                    self.draft = None;
                    return Some(ProjectAction::Save(valid));
                }
                Err(error) => {
                    self.report(now, error.to_string(), true);
                    self.focus_draft = true;
                }
            }
        } else if cancel {
            self.draft = None;
        }
        None
    }

    /// Mensaje temporal bajo la barra, sobre el resto del panel.
    fn paint_status(&mut self, ui: &Ui, layout: &Layout, now: f64) {
        if self.status.as_ref().is_some_and(|s| now > s.until) {
            self.status = None;
        }
        let Some(status) = self.status.as_ref().filter(|s| !s.text.is_empty()) else {
            return;
        };
        let color = if status.error { ERROR } else { TEXT };
        let layer = LayerId::new(Order::Tooltip, Id::unique("project_status"));
        let painter = ui.ctx().layer_painter(layer);
        let galley = painter.layout_no_wrap(
            crate::panels::header::display_name(&status.text, STATUS_MAX_CHARS),
            FontId::proportional(layout.len(FONT_VALUE)),
            color,
        );
        let padding = vec2(layout.len(8.0), layout.len(4.0));
        let origin = layout.pos(PROJECT_NAME.x, PROJECT_NAME.bottom() + 5.0);
        let frame = egui::Rect::from_min_size(origin, galley.size() + padding * 2.0);
        let radius = layout.len(RADIUS_CONTROL);
        painter.rect_filled(frame, radius, PANEL_HEADER);
        painter.rect_stroke(
            frame,
            radius,
            Stroke::new(layout.len(1.0), BORDER),
            StrokeKind::Inside,
        );
        painter.galley(origin + padding, galley, color);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_wraps_and_starts_at_an_end() {
        let names: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        assert_eq!(step_name(&names, None, 1).as_deref(), Some("a"));
        assert_eq!(step_name(&names, None, -1).as_deref(), Some("c"));
        assert_eq!(step_name(&names, Some("c"), 1).as_deref(), Some("a"));
        assert_eq!(step_name(&names, Some("a"), -1).as_deref(), Some("c"));
        assert_eq!(step_name(&names, Some("zz"), 1).as_deref(), Some("a"));
        assert_eq!(step_name(&[], None, 1), None);
    }

    #[test]
    fn refresh_lists_saved_projects() {
        let dir = tempfile::tempdir().unwrap();
        let library = sinte_preset::studio::project_library(dir.path());
        library
            .save(&sinte_preset::studio::Project::empty("Uno"))
            .unwrap();
        let bar = ProjectBar::new(Some(library));
        assert_eq!(bar.names, vec!["Uno".to_owned()]);
        assert!(!bar.is_editing());
    }
}
