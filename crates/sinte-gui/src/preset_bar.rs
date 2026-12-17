//! Barra PRESET (spec 005), en la cabecera: ◀, desplegable de presets (fábrica + usuario),
//! ▶ y SAVE, con marca `*` si el sonido difiere del preset cargado y mensajes de estado breves.
//!
//! [`PresetBrowser`] contiene la lógica (testeable sin ventana); [`PresetBar`] la dibuja.

use crate::layout::{DesignRect, HEADER_H, Layout};
use crate::panels::Hit;
use crate::sampler::SamplerSound;
use crate::theme::{BORDER, ERROR, FONT_LABEL, FONT_VALUE, PANEL_HEADER, RADIUS_CONTROL, TEXT};
use crate::widgets::button::{Button, Glyph};
use egui::{
    ComboBox, FontId, Id, Key, LayerId, Order, RichText, Stroke, StrokeKind, TextEdit, Ui, vec2,
};
use sinte_core::drums::DrumShared;
use sinte_core::sampler::SamplerParamId;
use sinte_core::singer::SingerParamId;
use sinte_core::{ParamStore, ParamStoreOf};
use sinte_preset::drums::{DrumKit, DrumKitFormat, drum_factory, drum_factory_names};
use sinte_preset::library::MAX_NAME_CHARS;
use sinte_preset::sampler::{SamplerFormat, SamplerPreset, sampler_factory, sampler_factory_names};
use sinte_preset::singer::{SingerFormat, SingerPreset, singer_factory, singer_factory_names};
use sinte_preset::{
    Preset, PresetError, PresetFormat, PresetLibrary, PresetLibraryOf, SinteFormat, factory,
    factory_names, validate_name,
};

/// Alto de los controles (diseño).
const BAR_H: f32 = 26.0;
/// Segundos que se muestra un mensaje de estado.
const STATUS_SECONDS: f64 = 3.0;
/// Caracteres máximos del mensaje de estado.
const STATUS_MAX_CHARS: usize = 72;

const fn rect(x: f32, w: f32) -> DesignRect {
    DesignRect::new(x, (HEADER_H - BAR_H) / 2.0, w, BAR_H)
}

/// Botón ◀.
pub const PREV: DesignRect = rect(132.0, 26.0);
/// Desplegable / campo de nombre.
pub const NAME: DesignRect = rect(162.0, 220.0);
/// Botón ▶ (y OK al guardar).
pub const NEXT: DesignRect = rect(386.0, 26.0);
/// Botón SAVE (y ✕ al guardar).
pub const SAVE: DesignRect = rect(420.0, 54.0);

/// Zonas interactivas de la barra.
pub fn hit_rects() -> Vec<Hit> {
    vec![
        ("preset_prev", PREV),
        ("preset_name", NAME),
        ("preset_next", NEXT),
        ("preset_save", SAVE),
    ]
}

/// Origen de un preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Embebido en el binario (solo lectura).
    Factory,
    /// Guardado por el usuario.
    User,
}

/// Tipo de preset que maneja la barra: Sinte (sobre su `ParamStore`) o un kit de la caja
/// de ritmos (sobre su `DrumShared`, spec 009). Misma barra, mismos gestos.
pub trait PresetKind: PresetFormat + 'static {
    /// Lo que el preset lee y escribe.
    type Target: ?Sized;
    /// Nombres de fábrica, en orden (el primero es el inicial).
    fn factory_names() -> Vec<&'static str>;
    /// Preset de fábrica por nombre.
    fn factory(name: &str) -> Option<Self::Preset>;
    /// Captura el panel.
    fn capture(name: &str, target: &Self::Target) -> Self::Preset;
    /// Aplica el preset al panel.
    fn apply(preset: &Self::Preset, target: &Self::Target);
    /// `true` si el panel coincide con el preset.
    fn matches(preset: &Self::Preset, target: &Self::Target) -> bool;
}

impl PresetKind for SinteFormat {
    type Target = ParamStore;

    fn factory_names() -> Vec<&'static str> {
        factory_names().collect()
    }

    fn factory(name: &str) -> Option<Preset> {
        factory(name)
    }

    fn capture(name: &str, target: &ParamStore) -> Preset {
        Preset::from_store(name, target)
    }

    fn apply(preset: &Preset, target: &ParamStore) {
        preset.apply(target);
    }

    fn matches(preset: &Preset, target: &ParamStore) -> bool {
        preset.matches(&target.values())
    }
}

impl PresetKind for DrumKitFormat {
    type Target = DrumShared;

    fn factory_names() -> Vec<&'static str> {
        drum_factory_names().collect()
    }

    fn factory(name: &str) -> Option<DrumKit> {
        drum_factory(name)
    }

    fn capture(name: &str, target: &DrumShared) -> DrumKit {
        DrumKit::from_shared(name, target)
    }

    fn apply(preset: &DrumKit, target: &DrumShared) {
        preset.apply(target);
    }

    fn matches(preset: &DrumKit, target: &DrumShared) -> bool {
        preset.matches(target)
    }
}

impl PresetKind for SamplerFormat {
    type Target = SamplerSound;

    fn factory_names() -> Vec<&'static str> {
        sampler_factory_names().collect()
    }

    fn factory(name: &str) -> Option<SamplerPreset> {
        sampler_factory(name)
    }

    fn capture(name: &str, target: &SamplerSound) -> SamplerPreset {
        SamplerPreset::from_store(name, &target.shared.params, target.loader.source())
    }

    fn apply(preset: &SamplerPreset, target: &SamplerSound) {
        // Parámetros ya; el sample en el hilo `sample-loader` (FR-1463 si falla).
        target.loader.apply_preset(preset, &target.shared.params);
    }

    fn matches(preset: &SamplerPreset, target: &SamplerSound) -> bool {
        preset.sample == target.loader.source()
            && preset.matches(&SamplerParamId::ALL.map(|id| target.shared.params.get(id)))
    }
}

impl PresetKind for SingerFormat {
    type Target = ParamStoreOf<SingerParamId>;

    fn factory_names() -> Vec<&'static str> {
        singer_factory_names().collect()
    }

    fn factory(name: &str) -> Option<SingerPreset> {
        singer_factory(name)
    }

    fn capture(name: &str, target: &ParamStoreOf<SingerParamId>) -> SingerPreset {
        SingerPreset::from_store(name, target)
    }

    fn apply(preset: &SingerPreset, target: &ParamStoreOf<SingerParamId>) {
        preset.apply(target);
    }

    fn matches(preset: &SingerPreset, target: &ParamStoreOf<SingerParamId>) -> bool {
        preset.matches(&SingerParamId::ALL.map(|id| target.get(id)))
    }
}

/// Un preset de la lista.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Nombre.
    pub name: String,
    /// Origen.
    pub source: Source,
}

impl Entry {
    fn factory(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            source: Source::Factory,
        }
    }
}

/// Estado y operaciones de la barra de presets (sin dibujo).
#[derive(Debug, Clone)]
pub struct PresetBrowser<K: PresetKind = SinteFormat> {
    library: Option<PresetLibraryOf<K>>,
    user: Vec<String>,
    current: Option<Entry>,
    /// Valores del preset cargado o guardado por última vez (para la marca `*`).
    reference: Option<K::Preset>,
}

impl PresetBrowser {
    /// Navegador de presets de Sinte; el sonido inicial es el preset de fábrica «Init».
    pub fn new(library: Option<PresetLibrary>) -> Self {
        Self::with_library(library)
    }
}

impl<K: PresetKind> PresetBrowser<K> {
    /// Crea el navegador; el sonido inicial es el primer preset de fábrica («Init»).
    pub fn with_library(library: Option<PresetLibraryOf<K>>) -> Self {
        let first = K::factory_names().first().copied();
        let mut browser = Self {
            library,
            user: Vec::new(),
            current: first.map(Entry::factory),
            reference: first.and_then(K::factory),
        };
        if let Err(error) = browser.refresh() {
            tracing::warn!(event = "preset_list_failed", %error);
        }
        browser
    }

    /// Vuelve a leer la lista de presets de usuario.
    ///
    /// # Errors
    /// Error de E/S al leer el directorio.
    pub fn refresh(&mut self) -> Result<(), PresetError> {
        self.user = match &self.library {
            Some(library) => library.list()?,
            None => Vec::new(),
        };
        Ok(())
    }

    /// `true` si hay dónde guardar presets de usuario.
    pub const fn can_save(&self) -> bool {
        self.library.is_some()
    }

    /// Presets de fábrica y luego los de usuario.
    pub fn entries(&self) -> Vec<Entry> {
        K::factory_names()
            .into_iter()
            .map(Entry::factory)
            .chain(self.user.iter().map(|name| Entry {
                name: name.clone(),
                source: Source::User,
            }))
            .collect()
    }

    /// Preset seleccionado.
    pub const fn current(&self) -> Option<&Entry> {
        self.current.as_ref()
    }

    /// `true` si el panel difiere del preset cargado.
    pub fn is_modified(&self, store: &K::Target) -> bool {
        self.reference
            .as_ref()
            .is_some_and(|preset| !K::matches(preset, store))
    }

    /// Carga `entry` en el panel. Devuelve el número de avisos de compatibilidad.
    ///
    /// # Errors
    /// Preset inexistente o ilegible.
    pub fn load(&mut self, entry: &Entry, store: &K::Target) -> Result<usize, PresetError> {
        let (preset, warnings) = match entry.source {
            Source::Factory => (K::factory(&entry.name).ok_or(PresetError::NotFound)?, 0),
            Source::User => {
                let library = self.library.as_ref().ok_or(PresetError::NotFound)?;
                let decoded = library.load(&entry.name)?;
                (decoded.preset, decoded.warnings.len())
            }
        };
        K::apply(&preset, store);
        // Referencia = lo que quedó en el panel (ya saneado).
        self.reference = Some(K::capture(K::name(&preset), store));
        self.current = Some(entry.clone());
        Ok(warnings)
    }

    /// Carga el preset anterior (`delta < 0`) o siguiente, en bucle.
    ///
    /// # Errors
    /// Ver [`PresetBrowser::load`].
    pub fn step(&mut self, delta: isize, store: &K::Target) -> Result<Option<Entry>, PresetError> {
        let entries = self.entries();
        let Some(len) = isize::try_from(entries.len()).ok().filter(|n| *n > 0) else {
            return Ok(None);
        };
        let position = self
            .current
            .as_ref()
            .and_then(|current| entries.iter().position(|e| e == current))
            .and_then(|p| isize::try_from(p).ok());
        let next = match position {
            Some(p) => (p + delta).rem_euclid(len),
            None => 0,
        };
        let Some(entry) = usize::try_from(next)
            .ok()
            .and_then(|i| entries.get(i))
            .cloned()
        else {
            return Ok(None);
        };
        self.load(&entry, store)?;
        Ok(Some(entry))
    }

    /// Nombre propuesto al guardar: el del preset de usuario actual, si lo es.
    pub fn suggested_name(&self) -> String {
        self.current
            .as_ref()
            .filter(|e| e.source == Source::User)
            .map(|e| e.name.clone())
            .unwrap_or_default()
    }

    /// Guarda el panel como preset de usuario. Devuelve el nombre guardado y si reemplazó
    /// uno existente.
    ///
    /// # Errors
    /// Sin directorio de presets, nombre no válido o error de E/S.
    pub fn save(&mut self, name: &str, store: &K::Target) -> Result<(String, bool), PresetError> {
        let name = validate_name(name)?;
        let library = self
            .library
            .as_ref()
            .ok_or(PresetError::Io("sin directorio de presets".into()))?;
        let replaced = library.exists(&name);
        let preset = K::capture(&name, store);
        library.save(&preset)?;
        self.refresh()?;
        self.reference = Some(preset);
        self.current = Some(Entry {
            name: name.clone(),
            source: Source::User,
        });
        Ok((name, replaced))
    }
}

/// Mensaje de estado temporal.
#[derive(Debug, Clone)]
struct Status {
    text: String,
    error: bool,
    until: f64,
}

/// Barra de presets con su estado de edición.
#[derive(Debug)]
pub struct PresetBar<K: PresetKind = SinteFormat> {
    browser: PresetBrowser<K>,
    /// Nombre que se está escribiendo (modo guardar).
    draft: Option<String>,
    focus_draft: bool,
    status: Option<Status>,
}

impl PresetBar {
    /// Barra de presets de Sinte sobre la biblioteca dada (`None`: solo presets de fábrica).
    pub fn new(library: Option<PresetLibrary>) -> Self {
        Self::with_library(library)
    }
}

impl<K: PresetKind> PresetBar<K> {
    /// Barra sobre la biblioteca dada (`None`: solo presets de fábrica).
    pub fn with_library(library: Option<PresetLibraryOf<K>>) -> Self {
        Self {
            browser: PresetBrowser::with_library(library),
            draft: None,
            focus_draft: false,
            status: None,
        }
    }

    fn report(&mut self, now: f64, result: Result<String, PresetError>) {
        let (text, error) = match result {
            Ok(text) => (text, false),
            Err(error) => {
                tracing::warn!(event = "preset_error", %error);
                (error.to_string(), true)
            }
        };
        self.status = Some(Status {
            text,
            error,
            until: now + STATUS_SECONDS,
        });
    }

    fn loaded_message(entry: &Entry, warnings: usize) -> String {
        tracing::info!(event = "preset_loaded", name = %entry.name, warnings);
        if warnings == 0 {
            format!("Cargado «{}»", entry.name)
        } else {
            format!("Cargado «{}» ({warnings} avisos)", entry.name)
        }
    }

    /// Dibuja la barra y procesa su interacción.
    pub fn show(&mut self, ui: &mut Ui, layout: &Layout, store: &K::Target) {
        let now = ui.input(|i| i.time);
        if self.draft.is_some() {
            self.show_save_form(ui, layout, store, now);
        } else {
            self.show_browser(ui, layout, store, now);
        }
        self.paint_status(ui, layout, now);
    }

    fn show_browser(&mut self, ui: &mut Ui, layout: &Layout, store: &K::Target, now: f64) {
        let steps = [
            (Button::new("preset_prev", PREV, Glyph::Prev), -1),
            (Button::new("preset_next", NEXT, Glyph::Next), 1),
        ];
        for (button, delta) in steps {
            if button.show(ui, layout) {
                let result = self
                    .browser
                    .step(delta, store)
                    .map(|entry| entry.map_or_else(String::new, |e| Self::loaded_message(&e, 0)));
                self.report(now, result);
            }
        }
        if let Some(entry) = self.preset_combo(ui, layout, store) {
            let result = self
                .browser
                .load(&entry, store)
                .map(|warnings| Self::loaded_message(&entry, warnings));
            self.report(now, result);
        }
        let save = Button {
            enabled: self.browser.can_save(),
            ..Button::new("preset_save", SAVE, Glyph::Text("SAVE"))
        };
        if save.show(ui, layout) {
            self.draft = Some(self.browser.suggested_name());
            self.focus_draft = true;
        }
    }

    /// Desplegable; devuelve el preset elegido, si se eligió uno.
    fn preset_combo(&self, ui: &mut Ui, layout: &Layout, store: &K::Target) -> Option<Entry> {
        let mut chosen = None;
        let current = self.browser.current().cloned();
        let mut label = current.as_ref().map_or("—".to_owned(), |e| e.name.clone());
        if self.browser.is_modified(store) {
            label.push_str(" *");
        }
        let screen = NAME.to_screen(layout);
        let size = layout.len(FONT_LABEL);
        ui.scope_builder(egui::UiBuilder::new().max_rect(screen), |ui| {
            // El desplegable nativo de egui ocupa exactamente el hueco de la barra.
            ui.spacing_mut().interact_size.y = screen.height();
            ComboBox::from_id_salt("preset_combo")
                .width(screen.width())
                .selected_text(RichText::new(label).size(size))
                .show_ui(ui, |ui| {
                    let mut section = None;
                    for entry in self.browser.entries() {
                        if section != Some(entry.source) {
                            if section.is_some() {
                                ui.separator();
                            }
                            ui.label(
                                RichText::new(match entry.source {
                                    Source::Factory => "Fábrica",
                                    Source::User => "Usuario",
                                })
                                .weak(),
                            );
                            section = Some(entry.source);
                        }
                        let selected = current.as_ref() == Some(&entry);
                        if ui.selectable_label(selected, &entry.name).clicked() {
                            chosen = Some(entry);
                        }
                    }
                });
        });
        chosen
    }

    fn show_save_form(&mut self, ui: &mut Ui, layout: &Layout, store: &K::Target, now: f64) {
        let Some(draft) = self.draft.as_mut() else {
            return;
        };
        let response = ui.put(
            NAME.to_screen(layout),
            TextEdit::singleline(draft)
                .char_limit(MAX_NAME_CHARS)
                .hint_text("nombre del preset")
                .font(FontId::proportional(layout.len(FONT_LABEL))),
        );
        if self.focus_draft {
            response.request_focus();
            self.focus_draft = false;
        }
        let enter = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let ok = Button::new("preset_ok", NEXT, Glyph::Text("OK")).show(ui, layout);
        let cancel = Button::new("preset_cancel", SAVE, Glyph::Close).show(ui, layout)
            || ui.input(|i| i.key_pressed(Key::Escape));
        if enter || ok {
            let name = draft.clone();
            match self.browser.save(&name, store) {
                Ok((saved, replaced)) => {
                    tracing::info!(event = "preset_saved", name = %saved, replaced);
                    let verb = if replaced { "Reemplazado" } else { "Guardado" };
                    self.report(now, Ok(format!("{verb} «{saved}»")));
                    self.draft = None;
                }
                // Nombre no válido: el formulario sigue abierto para corregirlo.
                Err(error) => {
                    self.report(now, Err(error));
                    self.focus_draft = true;
                }
            }
        } else if cancel {
            self.draft = None;
        }
    }

    /// Mensaje temporal bajo la barra, sobre el resto del panel (no desplaza nada).
    fn paint_status(&mut self, ui: &Ui, layout: &Layout, now: f64) {
        if self.status.as_ref().is_some_and(|s| now > s.until) {
            self.status = None;
        }
        let Some(status) = self.status.as_ref().filter(|s| !s.text.is_empty()) else {
            return;
        };
        let color = if status.error { ERROR } else { TEXT };
        let layer = LayerId::new(Order::Tooltip, Id::unique("preset_status"));
        let painter = ui.ctx().layer_painter(layer);
        let galley = painter.layout_no_wrap(
            crate::panels::header::display_name(&status.text, STATUS_MAX_CHARS),
            FontId::proportional(layout.len(FONT_VALUE)),
            color,
        );
        let padding = vec2(layout.len(8.0), layout.len(4.0));
        let origin = layout.pos(NAME.x, NAME.bottom() + 5.0);
        let frame = egui::Rect::from_min_size(origin, galley.size() + padding * 2.0);
        let radius = layout.len(RADIUS_CONTROL);
        painter.rect_filled(frame, radius, PANEL_HEADER);
        let border = Stroke::new(layout.len(1.0), BORDER);
        painter.rect_stroke(frame, radius, border, StrokeKind::Inside);
        painter.galley(origin + padding, galley, color);
        // El mensaje caduca solo: hay que repintar aunque no haya entrada.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(250));
    }

    /// `true` mientras se escribe un nombre (el teclado no debe tocar notas).
    pub const fn is_editing(&self) -> bool {
        self.draft.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::ParamId;

    fn browser() -> (tempfile::TempDir, PresetBrowser) {
        let dir = tempfile::tempdir().unwrap();
        let browser = PresetBrowser::new(Some(PresetLibrary::new(dir.path())));
        (dir, browser)
    }

    #[test]
    fn starts_on_init_and_unmodified() {
        let (_dir, b) = browser();
        let store = ParamStore::new();
        assert_eq!(b.current().map(|e| e.name.as_str()), Some("Init"));
        assert!(!b.is_modified(&store));
        store.set(ParamId::Cutoff, 500.0).unwrap();
        assert!(b.is_modified(&store));
    }

    #[test]
    fn stepping_cycles_through_factory_presets() {
        let (_dir, mut b) = browser();
        let store = ParamStore::new();
        let second = b.step(1, &store).unwrap().unwrap();
        assert_eq!(second.source, Source::Factory);
        assert_ne!(second.name, "Init");
        assert!(!b.is_modified(&store), "recién cargado");
        let back = b.step(-1, &store).unwrap().unwrap();
        assert_eq!(back.name, "Init");
        let last = b.step(-1, &store).unwrap().unwrap();
        assert_eq!(Some(&last), b.entries().last(), "da la vuelta");
    }

    #[test]
    fn save_then_reload_user_preset() {
        let (_dir, mut b) = browser();
        let store = ParamStore::new();
        store.set(ParamId::Cutoff, 345.0).unwrap();
        assert_eq!(b.save(" Mi Bajo ", &store), Ok(("Mi Bajo".into(), false)));
        assert_eq!(b.current().map(|e| e.source), Some(Source::User));
        assert!(!b.is_modified(&store));
        assert_eq!(b.suggested_name(), "Mi Bajo");
        assert_eq!(
            b.save("Mi Bajo", &store).map(|r| r.1),
            Ok(true),
            "reemplaza"
        );

        store.set(ParamId::Cutoff, 20_000.0).unwrap();
        let entry = b
            .entries()
            .into_iter()
            .find(|e| e.name == "Mi Bajo")
            .unwrap();
        assert_eq!(b.load(&entry, &store), Ok(0));
        assert!((store.get(ParamId::Cutoff) - 345.0).abs() < 1e-3);
    }

    #[test]
    fn without_library_only_factory_presets() {
        let mut b = PresetBrowser::new(None);
        assert!(!b.can_save());
        assert!(b.entries().iter().all(|e| e.source == Source::Factory));
        assert!(b.save("x", &ParamStore::new()).is_err());
    }

    #[test]
    fn invalid_names_are_rejected() {
        let (dir, mut b) = browser();
        assert!(matches!(
            b.save("../fuera", &ParamStore::new()),
            Err(PresetError::InvalidName(_))
        ));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn bar_controls_fit_in_the_header_in_order() {
        for pair in [PREV, NAME, NEXT, SAVE].windows(2) {
            assert!(pair[0].right() < pair[1].x);
        }
        assert!(crate::layout::HEADER.contains_rect(&SAVE));
    }
}
