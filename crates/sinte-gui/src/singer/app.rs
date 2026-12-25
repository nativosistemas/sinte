//! Panel de Sinte Voz (spec 022). Solo conoce abstracciones de `sinte-core` (`SingerShared`,
//! `LyricSender`, `NoteSink`): lo usan la app `sinte-voz` y la vista EDIT del Studio.

use super::panels;
use crate::app::refresh_period;
use crate::layout::Layout;
use crate::layout::singer::{
    CANVAS_H, CANVAS_W, KEYBOARD, LYRIC, LYRIC_FIELD, LYRIC_STATUS_POS, RESET_BUTTON,
};
use crate::pad::PadGeometry;
use crate::panels::header::{self, Brand};
use crate::play::PlayInput;
use crate::preset_bar::PresetBar;
use crate::screenshot::ScreenshotPlan;
use crate::theme::{ACCENT_FX, ACCENT_LFO, BG, ERROR, FONT_SMALL, TEXT_DIM, WARN};
use crate::widgets::button::{Button, Glyph};
use crate::widgets::lyric::LyricField;
use crate::widgets::meter::MeterBallistics;
use crate::widgets::{frame, paint};
use egui::{Align2, Ui};
use sinte_core::NoteSink;
use sinte_core::singer::{Lyric, LyricSender, LyricSheet, SingerShared, SungSyllable};
use sinte_preset::singer::{LyricOrigin, SingerFormat, SingerLibrary, parse_and_analyze_logged};
use std::sync::Arc;

/// Marca de la cabecera.
pub const BRAND: Brand = Brand {
    name: "SINTE",
    product: "VOZ",
    color: ACCENT_FX,
};

/// Teclado en pantalla de la voz.
pub const SINGER_PAD: PadGeometry = PadGeometry::new(KEYBOARD);

/// Campo de letra del panel.
pub const LYRIC_INPUT: LyricField = LyricField {
    id: "lyric",
    rect: LYRIC_FIELD,
    accent: ACCENT_LFO,
};

/// Letra del panel ya analizada: texto, sílabas para la tira y estado para el usuario.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LyricState {
    text: String,
    syllables: Vec<String>,
    sung: Vec<SungSyllable>,
    status: String,
    error: bool,
    warnings: bool,
}

impl LyricState {
    /// Estado con `text` ya analizado.
    pub fn new(text: &str) -> Self {
        let mut state = Self {
            text: text.to_owned(),
            ..Self::default()
        };
        state.analyze();
        state
    }

    /// Cambia el texto y lo analiza.
    pub fn set_text(&mut self, text: &str) {
        if self.text != text {
            text.clone_into(&mut self.text);
            self.analyze();
        }
    }

    /// Texto tal como lo escribió el usuario.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Textos de las sílabas (`-` para un melisma).
    pub fn syllables(&self) -> &[String] {
        &self.syllables
    }

    /// Mensaje para el usuario: cuántas sílabas, el primer aviso o el error.
    pub fn status(&self) -> &str {
        &self.status
    }

    /// `true` si la letra no se puede cantar.
    pub const fn is_error(&self) -> bool {
        self.error
    }

    /// La letra, si es válida y no está vacía.
    pub fn lyric(&self) -> Option<Lyric> {
        if self.error {
            return None;
        }
        Lyric::parse(&self.text).ok()
    }

    /// Hoja para cantar en vivo (vacía si la letra no es válida).
    pub fn sheet(&self) -> LyricSheet {
        LyricSheet::new(self.sung.clone())
    }

    /// Vuelve a analizar el texto (fuera del audio).
    pub fn analyze(&mut self) {
        self.syllables.clear();
        self.sung.clear();
        self.error = false;
        self.warnings = false;
        if self.text.trim().is_empty() {
            "Sin letra: se canta la vocal de VOWEL".clone_into(&mut self.status);
            return;
        }
        let result = parse_and_analyze_logged(&self.text, LyricOrigin::Gui);
        match result {
            Ok((_, analysis)) => {
                self.syllables = analysis
                    .syllables
                    .iter()
                    .map(|s| match s {
                        SungSyllable::Syllable(s) => s.text().to_owned(),
                        SungSyllable::Melisma => "-".to_owned(),
                    })
                    .collect();
                self.sung = analysis.syllables;
                self.warnings = !analysis.warnings.is_empty();
                self.status = analysis.warnings.first().map_or_else(
                    || format!("{} sílabas", self.syllables.len()),
                    ToString::to_string,
                );
            }
            Err(error) => {
                self.error = true;
                self.status = error.to_string();
            }
        }
    }
}

/// Dependencias inyectadas en el panel.
pub struct SingerContext {
    /// Estado compartido con el hilo de audio.
    pub shared: Arc<SingerShared>,
    /// Envío de la letra al motor para cantar en vivo (`None`: sin letra en vivo).
    pub lyrics: Option<LyricSender>,
    /// Destino de las notas del teclado.
    pub notes: Box<dyn NoteSink + Send>,
    /// Descripción del dispositivo de audio, si hay.
    pub audio_device: Option<String>,
    /// Puerto MIDI conectado, si hay.
    pub midi_port: Option<String>,
    /// Si se indica, captura la ventana en este archivo PPM y cierra (smoke test).
    pub screenshot: Option<std::path::PathBuf>,
    /// Presets de usuario (`<dir de presets>/voz/`); `None`: solo los de fábrica.
    pub presets: Option<SingerLibrary>,
    /// Letra inicial.
    pub lyric: String,
}

/// Panel de la voz.
pub struct SingerApp {
    ctx: SingerContext,
    play: PlayInput,
    presets: PresetBar<SingerFormat>,
    meter: MeterBallistics,
    lyric: LyricState,
    pending: Option<Box<LyricSheet>>,
    changed: bool,
    typing: bool,
    screenshot: Option<ScreenshotPlan>,
}

impl std::fmt::Debug for SingerApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SingerApp").finish_non_exhaustive()
    }
}

impl SingerApp {
    /// Crea el panel.
    pub fn new(ctx: SingerContext) -> Self {
        let screenshot = ctx.screenshot.clone().map(ScreenshotPlan::new);
        let presets = PresetBar::with_library(ctx.presets.clone());
        let lyric = LyricState::new(&ctx.lyric);
        let pending = Some(Box::new(lyric.sheet()));
        Self {
            ctx,
            play: PlayInput::new(SINGER_PAD),
            presets,
            meter: MeterBallistics::default(),
            lyric,
            pending,
            changed: false,
            typing: false,
            screenshot,
        }
    }

    /// Suelta todas las notas que el panel mantiene.
    pub fn release_all_notes(&mut self) {
        self.play.release_all(self.ctx.notes.as_mut());
    }

    /// Cambia el puerto MIDI de la cabecera.
    pub fn set_midi_port(&mut self, port: Option<String>) {
        self.ctx.midi_port = port;
    }

    /// Cambia la letra desde fuera (el Studio, al elegir otro clip). No cuenta como cambio.
    pub fn set_lyric_text(&mut self, text: &str) {
        if self.lyric.text() != text {
            self.lyric.set_text(text);
            self.pending = Some(Box::new(self.lyric.sheet()));
        }
    }

    /// Letra válida si el usuario la cambió desde la última llamada (`Some(None)`: la borró).
    pub fn take_lyric_change(&mut self) -> Option<Option<Lyric>> {
        if !std::mem::take(&mut self.changed) || self.lyric.is_error() {
            return None;
        }
        Some(self.lyric.lyric())
    }

    /// Letra del panel.
    pub const fn lyric(&self) -> &LyricState {
        &self.lyric
    }

    fn send_pending(&mut self) {
        if let (Some(sheet), Some(sender)) = (self.pending.take(), self.ctx.lyrics.as_mut()) {
            let syllables = sheet.len();
            // Cola llena: se reintenta en el siguiente frame.
            self.pending = sender.send(sheet).err();
            if self.pending.is_none() {
                tracing::debug!(event = "lyric_sheet_sent", syllables);
            }
        }
    }

    fn show_lyric(&mut self, ui: &mut Ui, layout: &Layout) {
        frame::module(ui.painter(), layout, LYRIC, Some("LETRA"), ACCENT_LFO);
        let current = (!self.lyric.syllables().is_empty())
            .then(|| self.ctx.shared.current_syllable())
            .and_then(|c| usize::try_from(c).ok());
        let mut text = self.lyric.text().to_owned();
        let syllables = self.lyric.syllables().to_vec();
        let response = LYRIC_INPUT.show(ui, layout, &mut text, &syllables, current);
        self.typing = response.focused;
        if response.changed {
            self.lyric.set_text(&text);
            if !self.lyric.is_error() {
                self.pending = Some(Box::new(self.lyric.sheet()));
                self.changed = true;
            }
        }
        if Button::new("lyric_reset", RESET_BUTTON, Glyph::Text("RESET")).show(ui, layout)
            && let Some(sender) = self.ctx.lyrics.as_mut()
        {
            let _ = sender.reset();
        }
        panels::show_engine(ui, layout, &self.ctx.shared.params);
        let color = if self.lyric.is_error() {
            ERROR
        } else if self.lyric.warnings {
            WARN
        } else {
            TEXT_DIM
        };
        paint::text(
            ui.painter(),
            layout,
            LYRIC_STATUS_POS,
            Align2::RIGHT_TOP,
            self.lyric.status(),
            FONT_SMALL,
            color,
        );
        self.send_pending();
    }

    /// Dibuja un frame del panel y atiende su entrada.
    pub fn show(&mut self, ui: &mut Ui) {
        let typing = self.presets.is_editing() || self.typing;
        self.play
            .handle_keyboard(ui, self.ctx.notes.as_mut(), typing);
        let shared = Arc::clone(&self.ctx.shared);
        let metrics = shared.metrics.snapshot();
        let dt = ui.input(|i| i.stable_dt);
        self.meter.update(shared.metrics.take_output_peak(), dt);

        let layout = Layout::fit_canvas(ui.max_rect(), CANVAS_W, CANVAS_H);
        ui.painter().rect_filled(ui.max_rect(), 0.0, BG);
        let header_status = header::Status {
            audio_device: self.ctx.audio_device.as_deref(),
            stream: shared.metrics.state(),
            midi_port: self.ctx.midi_port.as_deref(),
            metrics,
        };
        header::show_with(ui.painter(), &layout, &header_status, BRAND, CANVAS_W);
        self.presets.show(ui, &layout, &shared.params);
        self.show_lyric(ui, &layout);
        panels::show_all(ui, &layout, &shared.params, self.meter.levels());
        self.play.show(ui, &layout, self.ctx.notes.as_mut());

        let period = refresh_period(metrics.active_voices, self.meter.is_visible());
        ui.ctx().request_repaint_after(period);
        if let Some(plan) = &mut self.screenshot {
            plan.tick(ui.ctx());
        }
    }
}

#[cfg(feature = "standalone")]
impl eframe::App for SingerApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::singer::HEADER;
    use crate::layout::{DesignRect, MIN_HIT_SIZE};
    use crate::panels::Hit;
    use sinte_core::singer::SingerParamId;

    fn all_hits() -> Vec<(DesignRect, Vec<Hit>)> {
        let mut hits = vec![
            (HEADER, crate::preset_bar::hit_rects()),
            (
                LYRIC,
                vec![
                    ("lyric", LYRIC_INPUT.hit_rect()),
                    ("reset", RESET_BUTTON),
                    panels::engine_hit(),
                ],
            ),
            (KEYBOARD, SINGER_PAD.hit_rects()),
        ];
        hits.extend(panels::hit_rects());
        hits
    }

    #[test]
    fn controls_sit_inside_their_module_and_are_big_enough() {
        for (module, hits) in all_hits() {
            for (name, rect) in hits {
                assert!(module.contains_rect(&rect), "{name} se sale de su módulo");
                assert!(rect.w >= MIN_HIT_SIZE && rect.h >= MIN_HIT_SIZE, "{name}");
                assert!(module == HEADER || !rect.intersects(&HEADER), "{name}");
            }
        }
    }

    #[test]
    fn no_two_controls_overlap() {
        let hits: Vec<Hit> = all_hits().into_iter().flat_map(|(_, h)| h).collect();
        for (i, (name, rect)) in hits.iter().enumerate() {
            for (other_name, other) in hits.iter().skip(i + 1) {
                assert!(!rect.intersects(other), "{name} pisa {other_name}");
            }
        }
    }

    #[test]
    fn every_parameter_has_exactly_one_control() {
        let names: Vec<&str> = all_hits()
            .into_iter()
            .flat_map(|(_, h)| h)
            .map(|(name, _)| name)
            .collect();
        assert!(names.contains(&"lyric") && names.contains(&"reset"));
        for id in SingerParamId::ALL {
            let count = names.iter().filter(|n| **n == id.key()).count();
            assert_eq!(count, 1, "{id:?}");
        }
    }

    #[test]
    fn lyric_state_reports_syllables_warnings_and_errors() {
        let ok = LyricState::new("do-re-mi");
        assert_eq!(ok.syllables(), ["do", "re", "mi"]);
        assert_eq!(ok.status(), "3 sílabas");
        assert_eq!(ok.sheet().len(), 3);
        assert!(ok.lyric().is_some());
        let warn = LyricState::new("la @ la");
        assert!(warn.status().contains("Se ignoró"));
        let bad = LyricState::new("sol_es");
        assert!(bad.is_error() && bad.lyric().is_none());
        assert_eq!(bad.sheet().len(), 0);
        let empty = LyricState::new("");
        assert!(!empty.is_error() && empty.lyric().is_none());
    }
}
