//! Panel de la caja de ritmos (spec 009). Solo conoce abstracciones de `sinte-core`
//! (`DrumShared`, `NoteSink`): lo usan la aplicación `sinte-drums` y el plugin.

use super::keys::{KeyAction, action_for};
use super::panels::sequencer::{SequencerState, SequencerView};
use super::panels::{grid, instruments, output, sequencer};
use crate::app::refresh_period;
use crate::layout::Layout;
use crate::layout::drums::{CANVAS_H, CANVAS_W};
use crate::panels::header::{self, Brand};
use crate::preset_bar::PresetBar;
use crate::screenshot::ScreenshotPlan;
use crate::theme::{ACCENT_FILTER, BG};
use crate::widgets::meter::MeterBallistics;
use egui::{Event, Ui};
use sinte_core::constants::DRUM_SEQ_VELOCITY;
use sinte_core::drums::DrumShared;
use sinte_core::{Note, NoteEvent, NoteSink};
use sinte_preset::drums::{DrumKitFormat, DrumKitLibrary};
use std::sync::Arc;

/// Marca de la cabecera.
pub const BRAND: Brand = Brand {
    name: "SINTE",
    product: "DRUMS",
    color: ACCENT_FILTER,
};

/// Dependencias inyectadas en el panel (DIP: abstracciones del core, nunca el backend).
pub struct DrumsContext {
    /// Estado compartido con el hilo de audio.
    pub shared: Arc<DrumShared>,
    /// Destino de los golpes del teclado.
    pub notes: Box<dyn NoteSink + Send>,
    /// Descripción del dispositivo de audio, si hay.
    pub audio_device: Option<String>,
    /// Puerto MIDI conectado, si hay.
    pub midi_port: Option<String>,
    /// Si se indica, captura la ventana en este archivo PPM y cierra (smoke test).
    pub screenshot: Option<std::path::PathBuf>,
    /// El anfitrión marca tempo y transporte (plugin con transporte, FR-933).
    pub host_transport: bool,
    /// Biblioteca de kits de usuario (`None`: solo kits de fábrica).
    pub presets: Option<DrumKitLibrary>,
}

/// Panel de la caja.
pub struct DrumsApp {
    ctx: DrumsContext,
    presets: PresetBar<DrumKitFormat>,
    sequencer: SequencerState,
    meter: MeterBallistics,
    screenshot: Option<ScreenshotPlan>,
}

impl std::fmt::Debug for DrumsApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DrumsApp").finish_non_exhaustive()
    }
}

impl DrumsApp {
    /// Crea el panel.
    pub fn new(ctx: DrumsContext) -> Self {
        let screenshot = ctx.screenshot.clone().map(ScreenshotPlan::new);
        let presets = PresetBar::with_library(ctx.presets.clone());
        Self {
            presets,
            ctx,
            sequencer: SequencerState::default(),
            meter: MeterBallistics::default(),
            screenshot,
        }
    }

    /// Cambia el puerto MIDI que muestra la cabecera. La versión web (spec 016) lo conecta
    /// después de abrir el panel, cuando el navegador concede el acceso a MIDI.
    pub fn set_midi_port(&mut self, port: Option<String>) {
        self.ctx.midi_port = port;
    }

    /// Indica si el anfitrión marca tempo y transporte (lo actualiza el plugin).
    pub fn set_host_transport(&mut self, host: bool) {
        self.ctx.host_transport = host;
    }

    fn handle_keyboard(&mut self, ui: &Ui) {
        if ui.ctx().text_edit_focused() || self.presets.is_editing() {
            return;
        }
        let events = ui.input(|i| i.events.clone());
        for event in events {
            let Event::Key {
                key,
                physical_key,
                pressed: true,
                repeat: false,
                ..
            } = event
            else {
                continue;
            };
            match action_for(physical_key.unwrap_or(key)) {
                Some(KeyAction::TogglePlay) if !self.ctx.host_transport => {
                    let shared = &self.ctx.shared;
                    shared.request_play(!shared.play_requested());
                }
                Some(KeyAction::Hit(track)) => {
                    let note = Note::new(track.gm_note()).unwrap_or(Note::LOWEST);
                    let event = NoteEvent::note_on(note, DRUM_SEQ_VELOCITY);
                    if self.ctx.notes.send(event).is_err() {
                        tracing::debug!(event = "gui_hit_dropped", track = track.label());
                    }
                }
                _ => {}
            }
        }
    }

    /// Dibuja un frame del panel y atiende su entrada.
    pub fn show(&mut self, ui: &mut Ui) {
        self.handle_keyboard(ui);
        let shared = Arc::clone(&self.ctx.shared);
        let metrics = shared.metrics.snapshot();
        let dt = ui.input(|i| i.stable_dt);
        self.meter.update(shared.metrics.take_output_peak(), dt);

        let layout = Layout::fit_canvas(ui.max_rect(), CANVAS_W, CANVAS_H);
        ui.painter().rect_filled(ui.max_rect(), 0.0, BG);
        let status = header::Status {
            audio_device: self.ctx.audio_device.as_deref(),
            stream: shared.metrics.state(),
            midi_port: self.ctx.midi_port.as_deref(),
            metrics,
        };
        header::show_with(ui.painter(), &layout, &status, BRAND, CANVAS_W);
        self.presets.show(ui, &layout, &shared);
        let view = SequencerView {
            host_transport: self.ctx.host_transport,
        };
        sequencer::show(ui, &layout, &shared, &mut self.sequencer, view);
        output::show(ui, &layout, &shared.params, self.meter.levels());
        grid::show(ui, &layout, &shared);
        instruments::show(ui, &layout, &shared.params);

        let moving = shared.now_step().is_some() || metrics.active_voices > 0;
        let period = refresh_period(u8::from(moving), self.meter.is_visible());
        ui.ctx().request_repaint_after(period);
        if let Some(plan) = &mut self.screenshot {
            plan.tick(ui.ctx());
        }
    }
}

#[cfg(feature = "standalone")]
impl eframe::App for DrumsApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::super::panels::{grid, instruments, output, sequencer};
    use crate::layout::DesignRect;
    use crate::layout::MIN_HIT_SIZE;
    use crate::layout::drums::{GRID, INSTRUMENTS, OUTPUT, SEQUENCER};
    use crate::panels::Hit;
    use sinte_core::drums::DrumParamId;

    fn all_hits() -> Vec<(DesignRect, Vec<Hit>)> {
        vec![
            (crate::layout::drums::HEADER, crate::preset_bar::hit_rects()),
            (SEQUENCER, sequencer::hit_rects()),
            (OUTPUT, output::hit_rects()),
            (GRID, grid::hit_rects()),
            (INSTRUMENTS, instruments::hit_rects()),
        ]
    }

    #[test]
    fn controls_sit_inside_their_module_and_are_big_enough() {
        for (module, hits) in all_hits() {
            for (name, rect) in hits {
                assert!(module.contains_rect(&rect), "{name} se sale de su módulo");
                assert!(rect.w >= MIN_HIT_SIZE && rect.h >= MIN_HIT_SIZE, "{name}");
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
        for id in DrumParamId::ALL {
            let count = names.iter().filter(|n| **n == id.key()).count();
            assert_eq!(count, 1, "{id:?}");
        }
    }
}
