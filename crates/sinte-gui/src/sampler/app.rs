//! Panel del sampler (spec 014). Solo conoce abstracciones de `sinte-core` (`SamplerShared`,
//! `NoteSink`) y el `SampleLoader` de `sinte-preset`: lo usan la app `sinte-sampler` y el plugin.

use super::load::{last_dropped_path, pick_wav, request_path};
use super::panels::{amp, effects, filter, output, playback, sample};
use crate::app::refresh_period;
use crate::layout::Layout;
use crate::layout::sampler::{CANVAS_H, CANVAS_W, KEYBOARD};
use crate::pad::PadGeometry;
use crate::panels::header::{self, Brand};
use crate::play::PlayInput;
use crate::screenshot::ScreenshotPlan;
use crate::theme::{ACCENT_LFO, BG};
use crate::widgets::meter::MeterBallistics;
use crate::widgets::wave::WaveMarks;
use egui::Ui;
use sinte_core::sampler::{PlayMode, SamplerShared};
use sinte_core::{NoteSink, ParamSource};
use sinte_preset::sampler::loader::{SampleInfo, SampleLoader, SampleStatus};
use std::sync::Arc;

/// Marca de la cabecera.
pub const BRAND: Brand = Brand {
    name: "SINTE",
    product: "SAMPLER",
    color: ACCENT_LFO,
};

/// Teclado en pantalla del sampler.
pub const SAMPLER_PAD: PadGeometry = PadGeometry::new(KEYBOARD);

/// Dependencias inyectadas en el panel.
pub struct SamplerContext {
    /// Estado compartido con el hilo de audio.
    pub shared: Arc<SamplerShared>,
    /// Cargador de samples (único productor de swaps del motor).
    pub loader: Arc<SampleLoader>,
    /// Destino de las notas del teclado.
    pub notes: Box<dyn NoteSink + Send>,
    /// Descripción del dispositivo de audio, si hay.
    pub audio_device: Option<String>,
    /// Puerto MIDI conectado, si hay.
    pub midi_port: Option<String>,
    /// Si se indica, captura la ventana en este archivo PPM y cierra (smoke test).
    pub screenshot: Option<std::path::PathBuf>,
}

/// Panel del sampler.
pub struct SamplerApp {
    ctx: SamplerContext,
    play: PlayInput,
    meter: MeterBallistics,
    /// Último sample válido: sigue sonando aunque falle una carga posterior.
    current: Option<SampleInfo>,
    /// Error del propio panel (ruta no válida).
    panel_error: Option<&'static str>,
    screenshot: Option<ScreenshotPlan>,
}

impl std::fmt::Debug for SamplerApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SamplerApp").finish_non_exhaustive()
    }
}

impl SamplerApp {
    /// Crea el panel.
    pub fn new(ctx: SamplerContext) -> Self {
        let screenshot = ctx.screenshot.clone().map(ScreenshotPlan::new);
        Self {
            ctx,
            play: PlayInput::new(SAMPLER_PAD),
            meter: MeterBallistics::default(),
            current: None,
            panel_error: None,
            screenshot,
        }
    }

    /// Suelta todas las notas que el panel mantiene (al cerrar el editor del plugin).
    pub fn release_all_notes(&mut self) {
        self.play.release_all(self.ctx.notes.as_mut());
    }

    fn request(&mut self, path: &std::path::Path) {
        self.panel_error = request_path(self.ctx.loader.as_ref(), path).err();
    }

    fn marks(&self) -> WaveMarks {
        let p = self.ctx.shared.snapshot().playback;
        WaveMarks {
            start: p.start,
            end: p.end,
            loop_start: p.loop_start,
            loop_end: p.loop_end,
            looping: p.mode == PlayMode::Loop,
        }
    }

    /// Dibuja un frame del panel y atiende su entrada.
    pub fn show(&mut self, ui: &mut Ui) {
        self.play
            .handle_keyboard(ui, self.ctx.notes.as_mut(), false);
        let dropped = ui.input(|i| last_dropped_path(&i.raw.dropped_files));
        if let Some(path) = dropped {
            self.request(&path);
        }
        let status = self.ctx.loader.status();
        match &status {
            SampleStatus::Ready(info) => self.current = Some(info.clone()),
            SampleStatus::Empty => self.current = None,
            _ => {}
        }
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
        let marks = self.marks();
        let load = sample::show(
            ui,
            &layout,
            &status,
            self.current.as_ref(),
            marks,
            self.panel_error,
        );
        if load && let Some(path) = pick_wav() {
            self.request(&path);
        }
        let store = &shared.params;
        playback::show(ui, &layout, store);
        amp::show(ui, &layout, store);
        filter::show(ui, &layout, store);
        output::show(ui, &layout, store, self.meter.levels());
        effects::show(ui, &layout, store);
        self.play.show(ui, &layout, self.ctx.notes.as_mut());

        let moving = matches!(status, SampleStatus::Loading);
        let period = refresh_period(
            metrics.active_voices.max(u8::from(moving)),
            self.meter.is_visible(),
        );
        ui.ctx().request_repaint_after(period);
        if let Some(plan) = &mut self.screenshot {
            plan.tick(ui.ctx());
        }
    }
}

#[cfg(feature = "standalone")]
impl eframe::App for SamplerApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::sampler::{AMP, EFFECTS, FILTER, HEADER, OUTPUT, PLAYBACK, SAMPLE};
    use crate::layout::{DesignRect, MIN_HIT_SIZE};
    use crate::panels::Hit;
    use sinte_core::sampler::SamplerParamId;

    fn all_hits() -> Vec<(DesignRect, Vec<Hit>)> {
        vec![
            (SAMPLE, sample::hit_rects()),
            (PLAYBACK, playback::hit_rects()),
            (AMP, amp::hit_rects()),
            (FILTER, filter::hit_rects()),
            (OUTPUT, output::hit_rects()),
            (EFFECTS, effects::hit_rects()),
            (KEYBOARD, SAMPLER_PAD.hit_rects()),
        ]
    }

    #[test]
    fn controls_sit_inside_their_module_and_are_big_enough() {
        for (module, hits) in all_hits() {
            for (name, rect) in hits {
                assert!(module.contains_rect(&rect), "{name} se sale de su módulo");
                assert!(rect.w >= MIN_HIT_SIZE && rect.h >= MIN_HIT_SIZE, "{name}");
                assert!(!rect.intersects(&HEADER));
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

    /// Controles de la Historia 4 (MODE y loop): huecos reservados, sin control todavía.
    const PENDING_STORY_4: [SamplerParamId; 4] = [
        SamplerParamId::Mode,
        SamplerParamId::LoopStart,
        SamplerParamId::LoopEnd,
        SamplerParamId::Crossfade,
    ];

    #[test]
    fn every_parameter_has_exactly_one_control() {
        let names: Vec<&str> = all_hits()
            .into_iter()
            .flat_map(|(_, h)| h)
            .map(|(name, _)| name)
            .collect();
        assert!(names.contains(&"load"), "LOAD está en hit_rects()");
        for id in SamplerParamId::ALL {
            let count = names.iter().filter(|n| **n == id.key()).count();
            let expected = usize::from(!PENDING_STORY_4.contains(&id));
            assert_eq!(count, expected, "{id:?}");
        }
    }
}
