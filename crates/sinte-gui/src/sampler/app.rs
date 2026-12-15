//! Panel del sampler (spec 014). Solo conoce abstracciones de `sinte-core` (`SamplerShared`,
//! `NoteSink`) y el `SampleLoader` de `sinte-preset`: lo usan la app `sinte-sampler` y el plugin.

use super::load::{BrowserFiles, last_dropped, last_dropped_path, pick_wav, request_path};
use super::panels::{amp, effects, filter, output, playback, sample};
use crate::app::refresh_period;
use crate::layout::Layout;
use crate::layout::sampler::{CANVAS_H, CANVAS_W, KEYBOARD};
use crate::pad::PadGeometry;
use crate::panels::header::{self, Brand};
use crate::play::PlayInput;
use crate::preset_bar::PresetBar;
use crate::screenshot::ScreenshotPlan;
use crate::theme::{ACCENT_LFO, BG};
use crate::widgets::meter::MeterBallistics;
use crate::widgets::wave::WaveMarks;
use egui::Ui;
use sinte_core::phase::frame_to_fraction;
use sinte_core::sampler::region::SampleRegion;
use sinte_core::sampler::{PlayMode, PlaybackParams, SamplerShared};
use sinte_core::{NoteSink, ParamSource};
use sinte_preset::sampler::loader::{SampleInfo, SampleLoader, SampleStatus};
use sinte_preset::sampler::{SamplerFormat, SamplerLibrary};
use std::sync::Arc;

/// Marca de la cabecera.
pub const BRAND: Brand = Brand {
    name: "SINTE",
    product: "SAMPLER",
    color: ACCENT_LFO,
};

/// Teclado en pantalla del sampler.
pub const SAMPLER_PAD: PadGeometry = PadGeometry::new(KEYBOARD);

/// Marcas de la región que de verdad suena (corregida, research R6) sobre `frames` frames.
pub fn effective_marks(playback: &PlaybackParams, frames: u32) -> WaveMarks {
    let r = SampleRegion::new(playback, frames);
    let at = |frame| frame_to_fraction(frame, frames);
    WaveMarks {
        start: at(r.start),
        end: at(r.end),
        loop_start: at(r.loop_start),
        loop_end: at(r.loop_end),
        looping: playback.mode == PlayMode::Loop,
    }
}

/// Lo que lee y escribe un preset del sampler: los parámetros y el sample del cargador.
#[derive(Debug, Clone)]
pub struct SamplerSound {
    /// Parámetros (y métricas).
    pub shared: Arc<SamplerShared>,
    /// Cargador: sabe qué sample suena y carga el de un preset.
    pub loader: Arc<SampleLoader>,
}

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
    /// Presets de usuario (`<dir de presets>/sampler/`); `None`: solo los de fábrica.
    pub presets: Option<SamplerLibrary>,
    /// `true` si se aceptan archivos arrastrados a la ventana (en el plugin no: FR-1454).
    pub accept_drops: bool,
    /// Archivos del navegador (spec 017). Si hay, LOAD y soltar van por aquí y no por rutas.
    pub browser_files: Option<Box<dyn BrowserFiles>>,
}

/// Panel del sampler.
pub struct SamplerApp {
    ctx: SamplerContext,
    play: PlayInput,
    presets: PresetBar<SamplerFormat>,
    sound: SamplerSound,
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
        let presets = PresetBar::with_library(ctx.presets.clone());
        let sound = SamplerSound {
            shared: Arc::clone(&ctx.shared),
            loader: Arc::clone(&ctx.loader),
        };
        Self {
            ctx,
            play: PlayInput::new(SAMPLER_PAD),
            presets,
            sound,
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

    /// Cambia el puerto MIDI de la cabecera (la versión web conecta el MIDI después; spec 017).
    pub fn set_midi_port(&mut self, port: Option<String>) {
        self.ctx.midi_port = port;
    }

    fn request(&mut self, path: &std::path::Path) {
        self.panel_error = request_path(self.ctx.loader.as_ref(), path).err();
    }

    fn take_dropped(&mut self, ui: &Ui) {
        if let Some(files) = &self.ctx.browser_files {
            if let Some(file) = ui.input(|i| last_dropped(&i.raw.dropped_files)) {
                files.dropped(file);
            }
        } else if let Some(path) = ui.input(|i| last_dropped_path(&i.raw.dropped_files)) {
            self.request(&path);
        }
    }

    fn load_clicked(&mut self) {
        if let Some(files) = &self.ctx.browser_files {
            files.pick();
        } else if let Some(path) = pick_wav() {
            self.request(&path);
        }
    }

    fn marks(&self) -> WaveMarks {
        let p = self.ctx.shared.snapshot().playback;
        let frames = self.current.as_ref().map_or(0, |info| info.frames);
        effective_marks(&p, frames)
    }

    /// Dibuja un frame del panel y atiende su entrada.
    pub fn show(&mut self, ui: &mut Ui) {
        let typing = self.presets.is_editing();
        self.play
            .handle_keyboard(ui, self.ctx.notes.as_mut(), typing);
        if self.ctx.accept_drops {
            self.take_dropped(ui);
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
        self.presets.show(ui, &layout, &self.sound);
        let marks = self.marks();
        let load = sample::show(
            ui,
            &layout,
            &status,
            self.current.as_ref(),
            marks,
            self.panel_error,
        );
        if load {
            self.load_clicked();
        }
        let store = &shared.params;
        let frames = self.current.as_ref().map(|info| info.frames);
        playback::show(ui, &layout, store, &shared.snapshot().playback, frames);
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
            (HEADER, crate::preset_bar::hit_rects()),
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
        assert!(names.contains(&"load"), "LOAD está en hit_rects()");
        for id in SamplerParamId::ALL {
            let count = names.iter().filter(|n| **n == id.key()).count();
            assert_eq!(count, 1, "{id:?}");
        }
    }

    #[test]
    fn wave_marks_show_the_corrected_region() {
        let mut p = sinte_core::sampler::SamplerParams::default().playback;
        p.start = 0.6;
        p.end = 0.3;
        let m = effective_marks(&p, 1_000);
        assert!((m.start - 0.6).abs() < 1e-6 && (m.end - 0.664).abs() < 1e-6);
        assert!(!m.looping);
        p.mode = PlayMode::Loop;
        assert!(effective_marks(&p, 1_000).looping);
    }
}
