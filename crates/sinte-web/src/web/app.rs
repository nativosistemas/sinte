//! Aplicación `eframe` de la versión web: el mismo panel de Sinte Osc, más el estado que
//! solo existe en el navegador (stream de Web Audio y puertos Web MIDI que llegan tarde).

use super::midi::PortNames;
use sinte_audio::AudioOutput;
use sinte_gui::SinteApp;

/// Panel de Sinte Osc en el navegador.
pub struct WebApp {
    panel: SinteApp,
    midi_ports: PortNames,
    shown_midi: Option<String>,
    /// El stream suena mientras vive este valor.
    _audio: Option<AudioOutput>,
}

impl WebApp {
    /// Crea la aplicación con el panel ya configurado.
    pub fn new(panel: SinteApp, midi_ports: PortNames, audio: Option<AudioOutput>) -> Self {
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

impl eframe::App for WebApp {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        self.sync_midi();
        self.panel.show(ui);
    }
}
