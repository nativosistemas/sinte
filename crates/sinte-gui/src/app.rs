//! Aplicación egui: compone el panel, traduce teclado y ratón → eventos de nota y decide
//! cuándo repintar.

use crate::layout::Layout;
use crate::pad::SINTE_PAD;
use crate::panels::{effects, envelope, filter, header, lfo, oscillator, output};
use crate::play::PlayInput;
use crate::preset_bar::PresetBar;
use crate::screenshot::ScreenshotPlan;
use crate::theme::BG;
use crate::widgets::meter::MeterBallistics;
use egui::Ui;
use sinte_core::{EngineMetrics, MetricsSnapshot, NoteSink, ParamSource, ParamStore, VoiceMode};
use std::sync::Arc;
use std::time::Duration;

/// Periodo entre repintados en reposo (≥ 4 Hz para el medidor DSP, US4).
const IDLE_REFRESH: Duration = Duration::from_millis(200);
/// Periodo entre repintados mientras suena algo (medidor de nivel fluido, ≈ 30 Hz).
const ACTIVE_REFRESH: Duration = Duration::from_millis(33);

/// Dependencias inyectadas en la GUI (DIP: abstracciones del core, nunca el backend).
pub struct GuiContext {
    /// Parámetros compartidos con el hilo de audio.
    pub params: Arc<ParamStore>,
    /// Destino de los eventos de nota del teclado.
    pub notes: Box<dyn NoteSink + Send>,
    /// Métricas del motor.
    pub metrics: Arc<EngineMetrics>,
    /// Descripción del dispositivo de audio, si hay.
    pub audio_device: Option<String>,
    /// Puerto MIDI conectado, si hay.
    pub midi_port: Option<String>,
    /// Si se indica, captura la ventana en este archivo PPM y cierra (smoke test).
    pub screenshot: Option<std::path::PathBuf>,
    /// Biblioteca de presets de usuario (`None`: solo presets de fábrica).
    pub presets: Option<sinte_preset::PresetLibrary>,
}

/// Aplicación principal.
pub struct SinteApp {
    ctx: GuiContext,
    play: PlayInput,
    presets: PresetBar,
    meter: MeterBallistics,
    screenshot: Option<ScreenshotPlan>,
}

/// Periodo de repintado: rápido mientras hay voces o el medidor sigue cayendo; lento en
/// reposo para no gastar CPU con la ventana quieta (spec 007, FR-607).
pub fn refresh_period(active_voices: u8, meter_visible: bool) -> Duration {
    if active_voices > 0 || meter_visible {
        ACTIVE_REFRESH
    } else {
        IDLE_REFRESH
    }
}

pub use crate::play::lit_semitones;

impl SinteApp {
    /// Crea la aplicación.
    pub fn new(ctx: GuiContext) -> Self {
        let screenshot = ctx.screenshot.clone().map(ScreenshotPlan::new);
        let presets = PresetBar::new(ctx.presets.clone());
        Self {
            ctx,
            play: PlayInput::new(SINTE_PAD),
            presets,
            meter: MeterBallistics::default(),
            screenshot,
        }
    }

    fn handle_keyboard(&mut self, ui: &Ui) {
        let typing = self.presets.is_editing();
        self.play
            .handle_keyboard(ui, self.ctx.notes.as_mut(), typing);
    }

    /// Cambia el puerto MIDI que muestra la cabecera. La versión web (spec 015) lo conecta
    /// cuando el navegador concede el acceso, después de abrir el panel.
    pub fn set_midi_port(&mut self, port: Option<String>) {
        self.ctx.midi_port = port;
    }

    /// Suelta todo lo que el panel mantiene sonando: teclas, pad y notas retenidas por HOLD.
    /// El editor del plugin lo llama al cerrarse (el motor sigue vivo en el DAW).
    pub fn release_all_notes(&mut self) {
        self.play.release_all(self.ctx.notes.as_mut());
    }

    /// HOLD sigue el modo de voces: al cambiarlo se sueltan las notas retenidas.
    fn sync_voice_mode(&mut self) {
        let poly = self.ctx.params.snapshot().voice_mode == VoiceMode::Poly;
        self.play.sync_poly(self.ctx.notes.as_mut(), poly);
    }

    fn show_header(&mut self, ui: &mut Ui, layout: &Layout, metrics: MetricsSnapshot) {
        let status = header::Status {
            audio_device: self.ctx.audio_device.as_deref(),
            stream: self.ctx.metrics.state(),
            midi_port: self.ctx.midi_port.as_deref(),
            metrics,
        };
        header::show(ui.painter(), layout, &status);
        self.presets.show(ui, layout, &self.ctx.params);
    }

    /// Módulos de síntesis, en el orden del flujo de señal.
    fn show_modules(&self, ui: &Ui, layout: &Layout, active_voices: u8) {
        let store = &self.ctx.params;
        oscillator::show(ui, layout, store);
        filter::show(ui, layout, store);
        output::show(ui, layout, store, active_voices, self.meter.levels());
        lfo::show(ui, layout, store);
        envelope::FILTER.show(ui, layout, store);
        envelope::AMP.show(ui, layout, store);
        effects::show(ui, layout, store);
    }
}

#[cfg(feature = "standalone")]
impl eframe::App for SinteApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

impl SinteApp {
    /// Dibuja un frame del panel y atiende su entrada. No depende de la ventana que lo
    /// aloja: lo llaman la aplicación (`eframe`) y el editor del plugin (spec 008).
    pub fn show(&mut self, ui: &mut Ui) {
        self.sync_voice_mode();
        self.handle_keyboard(ui);
        let metrics = self.ctx.metrics.snapshot();
        let dt = ui.input(|i| i.stable_dt);
        self.meter.update(self.ctx.metrics.take_output_peak(), dt);

        let layout = Layout::fit(ui.max_rect());
        ui.painter().rect_filled(ui.max_rect(), 0.0, BG);
        self.show_header(ui, &layout, metrics);
        self.show_modules(ui, &layout, metrics.active_voices);
        self.play.show(ui, &layout, self.ctx.notes.as_mut());

        let period = refresh_period(metrics.active_voices, self.meter.is_visible());
        ui.ctx().request_repaint_after(period);
        if let Some(plan) = &mut self.screenshot {
            plan.tick(ui.ctx());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repaints_fast_only_while_something_moves() {
        assert_eq!(refresh_period(0, false), IDLE_REFRESH);
        assert_eq!(refresh_period(1, false), ACTIVE_REFRESH);
        assert_eq!(refresh_period(0, true), ACTIVE_REFRESH, "cola del medidor");
        assert!(
            IDLE_REFRESH <= Duration::from_millis(250),
            "medidor DSP ≥ 4 Hz"
        );
    }
}
