//! Aplicación `eframe` de la versión web: el mismo panel de escritorio, más el estado que solo
//! existe en el navegador (stream de Web Audio y puertos Web MIDI que llegan tarde).

use super::midi::PortNames;
use eframe::egui::Ui;
use sinte_audio::AudioOutput;
use sinte_gui::SinteApp;
use sinte_gui::drums::DrumsApp;

/// Lo que la versión web necesita de un panel de escritorio.
pub trait Panel {
    /// Dibuja un frame del panel.
    fn show(&mut self, ui: &mut Ui);
    /// Cambia el puerto MIDI que muestra la cabecera.
    fn set_midi_port(&mut self, port: Option<String>);
}

impl Panel for SinteApp {
    fn show(&mut self, ui: &mut Ui) {
        Self::show(self, ui);
    }

    fn set_midi_port(&mut self, port: Option<String>) {
        Self::set_midi_port(self, port);
    }
}

impl Panel for DrumsApp {
    fn show(&mut self, ui: &mut Ui) {
        Self::show(self, ui);
    }

    fn set_midi_port(&mut self, port: Option<String>) {
        Self::set_midi_port(self, port);
    }
}

/// Un panel en el navegador.
pub struct WebApp<P> {
    panel: P,
    midi_ports: PortNames,
    shown_midi: Option<String>,
    /// El stream suena mientras vive este valor.
    _audio: Option<AudioOutput>,
}

impl<P: Panel> WebApp<P> {
    /// Crea la aplicación con el panel ya configurado.
    pub fn new(panel: P, midi_ports: PortNames, audio: Option<AudioOutput>) -> Self {
        Self {
            panel,
            midi_ports,
            shown_midi: None,
            _audio: audio,
        }
    }

    /// La cabecera muestra los puertos MIDI que el navegador conectó después de abrir.
    fn sync_midi(&mut self) {
        let label = crate::midi_port_label(&self.midi_ports.borrow());
        if label != self.shown_midi {
            self.panel.set_midi_port(label.clone());
            self.shown_midi = label;
        }
    }
}

impl<P: Panel> eframe::App for WebApp<P> {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.sync_midi();
        self.panel.show(ui);
    }
}
