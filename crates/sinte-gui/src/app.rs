//! Aplicación egui: compone el panel, traduce teclado y ratón → eventos de nota y decide
//! cuándo repintar.

use crate::hold::Hold;
use crate::keyboard::{KeyAction, KeyboardState};
use crate::layout::Layout;
use crate::pad::{self, PadState};
use crate::panels::{effects, envelope, filter, header, lfo, oscillator, output};
use crate::preset_bar::PresetBar;
use crate::screenshot::ScreenshotPlan;
use crate::theme::{ACCENT_OSC, BG};
use crate::widgets::button::{Button, Glyph};
use crate::widgets::meter::MeterBallistics;
use egui::{Event, Key, Sense, Ui};
use sinte_core::{
    EngineMetrics, MetricsSnapshot, NoteEvent, NoteSink, ParamSource, ParamStore, VoiceMode,
};
use std::sync::Arc;
use std::time::Duration;

/// Velocidad fija de las notas del teclado del ordenador.
const KEYBOARD_VELOCITY: u8 = 100;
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
    keyboard: KeyboardState,
    pad: PadState,
    hold: Hold,
    presets: PresetBar,
    meter: MeterBallistics,
    focused: bool,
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

/// Semitonos (relativos al C de `octave`) de las notas que caen dentro del teclado en pantalla.
pub fn lit_semitones(octave: u8, notes: impl Iterator<Item = sinte_core::Note>) -> Vec<u8> {
    let base = (u16::from(octave) + 1) * 12;
    notes
        .filter_map(|note| u8::try_from(u16::from(note.value()).checked_sub(base)?).ok())
        .collect()
}

impl SinteApp {
    /// Crea la aplicación.
    pub fn new(ctx: GuiContext) -> Self {
        let screenshot = ctx.screenshot.clone().map(ScreenshotPlan::new);
        let presets = PresetBar::new(ctx.presets.clone());
        Self {
            ctx,
            keyboard: KeyboardState::default(),
            pad: PadState::default(),
            hold: Hold::default(),
            presets,
            meter: MeterBallistics::default(),
            focused: true,
            screenshot,
        }
    }

    /// Envía un evento de entrada pasando por HOLD.
    fn send(&mut self, event: NoteEvent) {
        for event in self.hold.filter(event).into_iter().flatten() {
            self.send_raw(event);
        }
    }

    fn send_raw(&mut self, event: NoteEvent) {
        if self.ctx.notes.send(event).is_err() {
            tracing::debug!(event = "gui_note_dropped", ?event);
        }
    }

    fn handle_keyboard(&mut self, ui: &Ui) {
        let (events, focused) =
            ui.input(|i| (i.events.clone(), i.viewport().focused.unwrap_or(true)));
        if self.focused && !focused {
            self.release_inputs();
        }
        self.focused = focused;
        for event in events {
            let Event::Key {
                key,
                physical_key,
                pressed,
                repeat,
                ..
            } = event
            else {
                continue;
            };
            // Mientras se escribe (nombre de preset) las teclas no tocan notas.
            if repeat || (pressed && (self.presets.is_editing() || ui.ctx().text_edit_focused())) {
                continue;
            }
            if key == Key::Space {
                if pressed {
                    self.toggle_hold();
                }
                continue;
            }
            let action = self.keyboard.on_key(physical_key.unwrap_or(key), pressed);
            self.apply(action);
        }
    }

    /// Al perder el foco se sueltan las notas pulsadas; con HOLD la retenida sigue sonando.
    fn release_inputs(&mut self) {
        if self.hold.enabled() {
            let held: Vec<_> = self.keyboard.held_notes().chain(self.pad.held()).collect();
            for note in held {
                self.send(NoteEvent::NoteOff { note });
            }
        } else {
            self.send(NoteEvent::AllNotesOff);
        }
        self.keyboard.release_all();
        self.pad.reset();
    }

    /// Suelta todo lo que el panel mantiene sonando: teclas, pad y notas retenidas por HOLD.
    /// El editor del plugin lo llama al cerrarse (el motor sigue vivo en el DAW).
    pub fn release_all_notes(&mut self) {
        let held: Vec<_> = self.keyboard.held_notes().chain(self.pad.held()).collect();
        for note in held {
            self.send_raw(NoteEvent::NoteOff { note });
        }
        for event in self.hold.set_enabled(false) {
            self.send_raw(event);
        }
        self.keyboard.release_all();
        self.pad.reset();
    }

    fn toggle_hold(&mut self) {
        for event in self.hold.toggle() {
            self.send_raw(event);
        }
        tracing::debug!(event = "hold_changed", enabled = self.hold.enabled());
    }

    /// HOLD sigue el modo de voces: al cambiarlo se sueltan las notas retenidas.
    fn sync_voice_mode(&mut self) {
        let poly = self.ctx.params.snapshot().voice_mode == VoiceMode::Poly;
        for event in self.hold.set_poly(poly) {
            self.send_raw(event);
        }
    }

    fn apply(&mut self, action: Option<KeyAction>) {
        match action {
            Some(KeyAction::NoteOn(note)) => {
                self.send(NoteEvent::note_on(note, KEYBOARD_VELOCITY));
            }
            Some(KeyAction::NoteOff(note)) => self.send(NoteEvent::NoteOff { note }),
            Some(KeyAction::Octave(octave)) => {
                tracing::debug!(event = "octave_changed", octave);
            }
            None => {}
        }
    }

    /// Teclado en pantalla: teclas, octava y HOLD.
    fn show_pad(&mut self, ui: &Ui, layout: &Layout) {
        self.pad_keys(ui, layout);
        let octave = self.keyboard.octave();
        let held = self.keyboard.held_notes().chain(self.pad.held());
        let lit = lit_semitones(octave, held.chain(self.hold.latched()));
        pad::paint(ui.painter(), layout, octave, &|s| lit.contains(&s));
        self.pad_buttons(ui, layout);
    }

    /// Ratón / táctil sobre las teclas → eventos de nota.
    fn pad_keys(&mut self, ui: &Ui, layout: &Layout) {
        let octave = self.keyboard.octave();
        let response = ui.interact(
            pad::KEYS.to_screen(layout),
            ui.scope_id().with("note_pad"),
            Sense::click_and_drag(),
        );
        let target = if response.is_pointer_button_down_on() {
            response
                .interact_pointer_pos()
                .and_then(|p| {
                    let (x, y) = layout.to_design(p);
                    pad::semitone_at(x, y)
                })
                .and_then(|semitone| pad::pad_note(octave, semitone))
        } else {
            None
        };
        for event in self.pad.update(target).into_iter().flatten() {
            self.send(event);
        }
    }

    /// Botones de octava y HOLD.
    fn pad_buttons(&mut self, ui: &Ui, layout: &Layout) {
        if Button::new("octave_down", pad::OCTAVE_DOWN, Glyph::Minus).show(ui, layout) {
            let action = self.keyboard.octave_down();
            self.apply(action);
        }
        if Button::new("octave_up", pad::OCTAVE_UP, Glyph::Plus).show(ui, layout) {
            let action = self.keyboard.octave_up();
            self.apply(action);
        }
        let hold = Button {
            active: self.hold.enabled().then_some(ACCENT_OSC),
            ..Button::new("hold", pad::HOLD_BUTTON, Glyph::Text("HOLD (espacio)"))
        };
        if hold.show(ui, layout) {
            self.toggle_hold();
        }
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
        self.show_pad(ui, &layout);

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
    use sinte_core::Note;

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

    #[test]
    fn lit_keys_are_relative_to_the_base_octave() {
        let notes = [59, 60, 61, 96, 127].map(|v| Note::new(v).unwrap());
        // Octava 4 ⇒ C4 = 60 es el semitono 0; lo que queda por debajo se descarta.
        assert_eq!(lit_semitones(4, notes.into_iter()), [0, 1, 36, 67]);
    }
}
