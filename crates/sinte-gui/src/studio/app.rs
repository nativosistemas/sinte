//! Ventana del estudio: compone cabecera, transporte, ARRANGE, MIXER y la vista EDIT, traduce el
//! teclado en notas para la pista seleccionada, cierra las tomas y ejecuta las acciones de
//! proyecto. Solo conoce abstracciones de `sinte-core` (`StudioShared`, colas, `NoteSink`).

use super::keys::{StudioKey, is_reserved, shortcut};
use super::panels::tracks::{self, ArrangeAction, ArrangeState, Playback};
use super::panels::transport::{self, TransportAction, TransportView};
use super::panels::{mixer, track_name};
use super::project_bar::{ProjectAction, ProjectBar};
use super::session::{self, Session, TakeOutcome};
use crate::app::{GuiContext, SinteApp, refresh_period};
use crate::drums::{DrumsApp, DrumsContext};
use crate::keyboard::{KeyAction, KeyboardState};
use crate::layout::Layout;
use crate::layout::studio::{CANVAS_H, CANVAS_W, EDITOR, STATUS_X};
use crate::panels::header::{self, Brand};
use crate::sampler::{BrowserFiles, SamplerApp, SamplerContext};
use crate::screenshot::ScreenshotPlan;
use crate::singer::{SingerApp, SingerContext};
use crate::theme::{ACCENT_LFO, BG};
use crate::widgets::meter::MeterBallistics;
use egui::{Event, Ui};
use sinte_core::constants::{DRUM_SEQ_VELOCITY, STUDIO_MAX_TRACKS};
use sinte_core::singer::LyricSender;
use sinte_core::studio::{RecorderConsumer, SongSender, StudioShared, TrackIndex, TrackKind};
use sinte_core::{Note, NoteEvent, NoteSink, QueueFull};
use sinte_preset::PresetLibrary;
use sinte_preset::drums::{DrumKitLibrary, drum_library};
use sinte_preset::sampler::loader::{LoadOrigin, SampleLoader, SampleRef, SampleStatus};
use sinte_preset::sampler::{SamplerLibrary, sampler_library};
use sinte_preset::singer::{SingerLibrary, singer_library};
use sinte_preset::studio::{Project, ProjectLibrary, project_library};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

/// Marca de la cabecera.
pub const BRAND: Brand = Brand {
    name: "SINTE",
    product: "STUDIO",
    color: ACCENT_LFO,
};

/// Velocidad de las notas del teclado del ordenador en pistas SINTE.
const KEYBOARD_VELOCITY: u8 = 100;
/// Segundos durante los que − TRACK espera la confirmación.
const CONFIRM_SECONDS: f64 = 3.0;
/// Segundos entre comprobaciones de «cambios sin guardar».
const DIRTY_CHECK_SECONDS: f64 = 0.5;

/// Exporta un proyecto a un WAV (lo inyecta la app: a un archivo junto al proyecto en el
/// escritorio, a una descarga en el navegador). Corre en un hilo aparte si la plataforma lo
/// permite y, si no, en el de la GUI (spec 018). Devuelve el mensaje para el usuario.
pub type Exporter = Arc<dyn Fn(Project) -> Result<String, String> + Send + Sync>;

/// Crea el acceso a archivos del navegador del editor de una pista SAMPLER (spec 018); `None`
/// en el escritorio, donde se usan el diálogo nativo y las rutas.
pub type BrowserFilesFactory =
    Arc<dyn Fn(&Arc<SampleLoader>) -> Box<dyn BrowserFiles> + Send + Sync>;

/// Bibliotecas que usan el estudio y sus editores incrustados. Cada una es opcional: sin ella,
/// su barra muestra solo lo de fábrica.
#[derive(Debug, Clone, Default)]
pub struct StudioLibraries {
    /// Presets de las pistas SINTE.
    pub synth: Option<PresetLibrary>,
    /// Kits de las pistas DRUMS.
    pub drums: Option<DrumKitLibrary>,
    /// Presets de las pistas SAMPLER.
    pub sampler: Option<SamplerLibrary>,
    /// Presets de las pistas VOZ (spec 022).
    pub singer: Option<SingerLibrary>,
    /// Proyectos del estudio.
    pub projects: Option<ProjectLibrary>,
}

impl StudioLibraries {
    /// Las cuatro bibliotecas dentro del directorio de presets del escritorio (`None`: ninguna).
    pub fn in_dir(presets_dir: Option<&Path>) -> Self {
        presets_dir.map_or_else(Self::default, |dir| Self {
            synth: Some(PresetLibrary::new(dir)),
            drums: Some(drum_library(dir)),
            sampler: Some(sampler_library(dir)),
            singer: Some(singer_library(dir)),
            projects: Some(project_library(dir)),
        })
    }
}

/// Destino de notas compartido por el estudio y sus paneles incrustados. El `Mutex` solo lo toman
/// hilos de la GUI; el audio lee la cola `rtrb` que hay detrás, sin locks.
#[derive(Clone)]
pub struct SharedSink(Arc<Mutex<Box<dyn NoteSink + Send>>>);

impl SharedSink {
    /// Comparte `sink`.
    pub fn new(sink: Box<dyn NoteSink + Send>) -> Self {
        Self(Arc::new(Mutex::new(sink)))
    }
}

impl NoteSink for SharedSink {
    fn send(&mut self, event: NoteEvent) -> Result<(), QueueFull> {
        self.0.lock().map_err(|_| QueueFull)?.send(event)
    }
}

/// Dependencias inyectadas en el estudio.
pub struct StudioContext {
    /// Estado compartido con el audio.
    pub shared: Arc<StudioShared>,
    /// Canciones compiladas hacia el audio.
    pub songs: SongSender,
    /// Mensajes de grabación desde el audio.
    pub recorder: RecorderConsumer,
    /// Destino de las notas en vivo (teclado y paneles).
    pub notes: Box<dyn NoteSink + Send>,
    /// Descripción del dispositivo de audio, si hay.
    pub audio_device: Option<String>,
    /// Puerto MIDI conectado, si hay.
    pub midi_port: Option<String>,
    /// Si se indica, captura la ventana en este archivo PPM y cierra (smoke test).
    pub screenshot: Option<PathBuf>,
    /// Bibliotecas de presets, kits y proyectos.
    pub libraries: StudioLibraries,
    /// Exportador a WAV.
    pub exporter: Option<Exporter>,
    /// Acceso a archivos del navegador para los editores SAMPLER (`None` en el escritorio).
    pub browser_files: Option<BrowserFilesFactory>,
    /// Proyecto que se abre al arrancar.
    pub project: Option<Project>,
    /// Un cargador de samples por ranura (pistas SAMPLER, spec 014), conectado ya a su motor
    /// o a la espera de él.
    pub samplers: Vec<Arc<SampleLoader>>,
    /// Envío de la letra en vivo de cada ranura (pistas VOZ, spec 022); vacío: sin letra en vivo.
    pub lyrics: Vec<Option<LyricSender>>,
}

/// Panel incrustado de una pista.
enum Editor {
    Sinte(Box<SinteApp>),
    Drums(Box<DrumsApp>),
    Sampler(Box<SamplerApp>),
    Singer(Box<SingerApp>),
}

impl Editor {
    fn show(&mut self, ui: &mut Ui) {
        match self {
            Self::Sinte(app) => app.show(ui),
            Self::Drums(app) => app.show(ui),
            Self::Sampler(app) => app.show(ui),
            Self::Singer(app) => app.show(ui),
        }
    }

    fn release(&mut self) {
        match self {
            Self::Sinte(app) => app.release_all_notes(),
            Self::Sampler(app) => app.release_all_notes(),
            Self::Singer(app) => app.release_all_notes(),
            Self::Drums(_) => {}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Arrange,
    Edit(TrackIndex),
}

/// Estudio.
pub struct StudioApp {
    shared: Arc<StudioShared>,
    songs: SongSender,
    recorder: RecorderConsumer,
    notes: SharedSink,
    audio_device: Option<String>,
    midi_port: Option<String>,
    libraries: StudioLibraries,
    exporter: Option<Exporter>,
    browser_files: Option<BrowserFilesFactory>,
    export_rx: Option<mpsc::Receiver<Result<String, String>>>,
    session: Session,
    arrange: ArrangeState,
    project_bar: ProjectBar,
    project_name: Option<String>,
    saved: Project,
    dirty: bool,
    dirty_checked_at: f64,
    editors: Vec<Option<(TrackKind, Editor)>>,
    samplers: Vec<Arc<SampleLoader>>,
    lyrics: Vec<Option<LyricSender>>,
    /// Clip cuya letra muestra el editor VOZ abierto.
    lyric_clip: Option<usize>,
    view: View,
    keyboard: KeyboardState,
    focused: bool,
    meters: [MeterBallistics; STUDIO_MAX_TRACKS + 1],
    confirm_remove_until: f64,
    screenshot: Option<ScreenshotPlan>,
}

impl std::fmt::Debug for StudioApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StudioApp").finish_non_exhaustive()
    }
}

impl StudioApp {
    /// Crea el estudio (y abre el proyecto inicial, si hay).
    pub fn new(ctx: StudioContext) -> Self {
        let library = ctx.libraries.projects.clone();
        let mut app = Self {
            shared: ctx.shared,
            songs: ctx.songs,
            recorder: ctx.recorder,
            notes: SharedSink::new(ctx.notes),
            audio_device: ctx.audio_device,
            midi_port: ctx.midi_port,
            libraries: ctx.libraries,
            exporter: ctx.exporter,
            browser_files: ctx.browser_files,
            export_rx: None,
            session: Session::default(),
            arrange: ArrangeState::default(),
            project_bar: ProjectBar::new(library),
            project_name: None,
            saved: Project::empty(""),
            dirty: false,
            dirty_checked_at: 0.0,
            editors: (0..STUDIO_MAX_TRACKS).map(|_| None).collect(),
            samplers: ctx.samplers,
            lyrics: ctx.lyrics,
            lyric_clip: None,
            view: View::Arrange,
            keyboard: KeyboardState::default(),
            focused: true,
            meters: [MeterBallistics::default(); STUDIO_MAX_TRACKS + 1],
            confirm_remove_until: 0.0,
            screenshot: ctx.screenshot.map(ScreenshotPlan::new),
        };
        let project = ctx.project.unwrap_or_else(|| Project::empty(""));
        let name = (!project.name.is_empty()).then(|| project.name.clone());
        app.apply_project(project, name);
        app
    }

    /// Cambia el puerto MIDI que muestran la cabecera y los editores (el navegador lo conoce
    /// después de arrancar, spec 018).
    pub fn set_midi_port(&mut self, port: Option<String>) {
        for (_, editor) in self.editors.iter_mut().flatten() {
            match editor {
                Editor::Sinte(app) => app.set_midi_port(port.clone()),
                Editor::Drums(app) => app.set_midi_port(port.clone()),
                Editor::Sampler(app) => app.set_midi_port(port.clone()),
                Editor::Singer(app) => app.set_midi_port(port.clone()),
            }
        }
        self.midi_port = port;
    }

    fn send(&mut self, event: NoteEvent) {
        if self.notes.send(event).is_err() {
            tracing::debug!(event = "gui_note_dropped", ?event);
        }
    }

    fn library(&self) -> Option<&ProjectLibrary> {
        self.project_bar.library()
    }

    // --- proyecto ---

    fn apply_project(&mut self, project: Project, name: Option<String>) {
        self.shared.request_play(false);
        self.shared.request_record(false);
        let arrangement = project.apply(&self.shared);
        self.load_samples(&project);
        tracing::info!(
            event = "studio_project_loaded",
            name = %project.name,
            tracks = project.tracks.len(),
            clips = arrangement.clips().len()
        );
        self.session.replace(arrangement);
        self.release_editors();
        self.editors = (0..STUDIO_MAX_TRACKS).map(|_| None).collect();
        self.view = View::Arrange;
        self.shared
            .select(self.shared.tracks().map(|(t, _)| t).next());
        self.shared.request_locate(0);
        self.arrange.reset();
        self.project_bar.choose(name.as_deref());
        self.project_name = name;
        self.saved = project;
        self.dirty = false;
    }

    fn loader(&self, track: TrackIndex) -> Option<&Arc<SampleLoader>> {
        self.samplers.get(track.get())
    }

    /// Carga (en este hilo, < 1 s cada uno) el sample de cada pista SAMPLER del proyecto y
    /// descarga el de las demás ranuras. Un sample que falla deja la pista en silencio con el
    /// aviso en su panel EDIT (FR-1463).
    fn load_samples(&self, project: &Project) {
        let mut wanted: Vec<Option<&SampleRef>> = vec![None; self.samplers.len()];
        for (track, sample) in project.sample_refs() {
            if let Some(slot) = wanted.get_mut(track.get()) {
                *slot = Some(sample);
            }
        }
        for (loader, sample) in self.samplers.iter().zip(wanted) {
            match sample {
                // Ya cargado (al arrancar, antes que el audio): no se relee.
                Some(sample)
                    if loader.source() == *sample
                        && matches!(loader.status(), SampleStatus::Ready(_)) => {}
                Some(sample) => {
                    let _ = loader.load_now(sample, LoadOrigin::Project);
                }
                None if loader.source() != SampleRef::None => {
                    let _ = loader.load_now(&SampleRef::None, LoadOrigin::Project);
                }
                None => {}
            }
        }
    }

    fn capture(&self) -> Project {
        let name = self.project_name.clone().unwrap_or_default();
        Project::capture_with(name, &self.shared, self.session.arrangement(), |t| {
            self.loader(t).map_or(SampleRef::None, |l| l.source())
        })
    }

    fn check_dirty(&mut self, now: f64) {
        if now - self.dirty_checked_at < DIRTY_CHECK_SECONDS {
            return;
        }
        self.dirty_checked_at = now;
        let mut current = self.capture();
        current.name.clone_from(&self.saved.name);
        self.dirty = current != self.saved;
    }

    fn project_action(&mut self, action: ProjectAction, now: f64) {
        match action {
            ProjectAction::Open(name) => self.open(&name, now),
            ProjectAction::New => {
                self.apply_project(Project::empty(""), None);
                self.project_bar.report(now, "Proyecto nuevo", false);
            }
            ProjectAction::Save(name) => self.save(name, now),
            ProjectAction::Export => self.export(now),
        }
    }

    fn open(&mut self, name: &str, now: f64) {
        let Some(result) = self.library().map(|l| l.load(name)) else {
            return;
        };
        match result {
            Ok(project) => {
                self.apply_project(project, Some(name.to_owned()));
                self.project_bar
                    .report(now, format!("Abierto «{name}»"), false);
            }
            Err(error) => {
                tracing::warn!(event = "studio_project_rejected", reason = %error);
                self.project_bar.report(now, error.to_string(), true);
            }
        }
    }

    fn save(&mut self, name: String, now: f64) {
        let mut project = self.capture();
        project.name.clone_from(&name);
        let Some(result) = self.library().map(|l| l.save(&project)) else {
            return;
        };
        match result {
            Ok(path) => {
                let path = path
                    .as_deref()
                    .map_or_else(|| "navegador".into(), |p| p.display().to_string());
                tracing::info!(event = "studio_project_saved", name = %name, path = %path);
                self.project_bar.refresh();
                self.project_bar.choose(Some(&name));
                self.project_bar
                    .report(now, format!("Guardado «{name}»"), false);
                self.project_name = Some(name);
                self.saved = project;
                self.dirty = false;
            }
            Err(error) => self.project_bar.report(now, error.to_string(), true),
        }
    }

    fn export(&mut self, now: f64) {
        if self.project_name.is_none() {
            self.project_bar
                .report(now, "Guarda el proyecto (SAVE) antes de exportar", true);
            return;
        }
        if self.session.arrangement().is_empty() {
            self.project_bar
                .report(now, "No hay clips que exportar", true);
            return;
        }
        let Some(exporter) = self.exporter.clone() else {
            return;
        };
        let project = self.capture();
        let (tx, rx) = mpsc::channel();
        let background = {
            let exporter = Arc::clone(&exporter);
            let project = project.clone();
            std::thread::Builder::new()
                .name("studio-export".to_owned())
                .spawn(move || {
                    let _ = tx.send(exporter(project));
                })
        };
        if background.is_ok() {
            self.export_rx = Some(rx);
            self.project_bar.report(now, "Exportando…", false);
        } else {
            // Sin hilos (navegador, spec 018): se exporta aquí mismo; la GUI espera.
            self.finish_export(exporter(project), now);
        }
    }

    fn finish_export(&mut self, result: Result<String, String>, now: f64) {
        match result {
            Ok(message) => self.project_bar.report(now, message, false),
            Err(error) => {
                tracing::error!(event = "studio_export_failed", reason = %error);
                self.project_bar.report(now, error, true);
            }
        }
    }

    fn poll_export(&mut self, now: f64) {
        let Some(rx) = &self.export_rx else { return };
        match rx.try_recv() {
            Ok(result) => {
                self.export_rx = None;
                self.finish_export(result, now);
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => self.export_rx = None,
        }
    }

    // --- grabación ---

    fn drain_recorder(&mut self, now: f64) {
        while let Some(message) = self.recorder.pop() {
            if let Some(outcome) = self.session.on_recorder(message, now) {
                self.report_take(outcome, now);
            }
        }
        if let Some(outcome) = self.session.check_lost_take(&self.shared, now) {
            self.report_take(outcome, now);
        }
    }

    fn report_take(&mut self, outcome: TakeOutcome, now: f64) {
        if let TakeOutcome::Recorded {
            track,
            notes,
            bars,
            truncated,
        } = outcome
        {
            tracing::info!(
                event = "studio_take_recorded",
                track = track.number(),
                notes,
                bars
            );
            if truncated {
                tracing::warn!(
                    event = "studio_take_truncated",
                    limit = sinte_core::constants::STUDIO_MAX_NOTES
                );
                self.project_bar
                    .report(now, "Límite de notas alcanzado: la toma se recortó", true);
            }
        }
    }

    // --- acciones ---

    fn transport_action(&mut self, action: TransportAction, now: f64) {
        let shared = Arc::clone(&self.shared);
        match action {
            TransportAction::ReturnToStart => {
                shared.request_locate(0);
                self.arrange.reset();
            }
            TransportAction::TogglePlay => {
                let play = !shared.play_requested();
                shared.request_play(play);
                if !play {
                    shared.request_record(false);
                }
            }
            TransportAction::ToggleRecord => self.toggle_record(now),
            TransportAction::AddTrack(kind) => {
                let added = session::add_track(&shared, kind);
                if let Some(track) = added
                    && kind == TrackKind::Sampler
                    && let (Some(loader), sinte_preset::studio::Sound::Sampler(init)) = (
                        self.loader(track),
                        sinte_preset::studio::Sound::default_for(kind),
                    )
                {
                    // Una pista SAMPLER nueva empieza en «Init» (seno de fábrica).
                    loader.apply_preset(&init, &shared.slot(track).sampler.params);
                }
                if let Some(slot) = added.and_then(|track| self.editors.get_mut(track.get())) {
                    *slot = None;
                }
            }
            TransportAction::RemoveTrack => self.remove_selected_track(now),
            TransportAction::Undo => {
                self.session.undo();
            }
            TransportAction::Redo => {
                self.session.redo();
            }
            TransportAction::Duplicate => {
                if let Err(error) = self.session.duplicate_selected() {
                    self.project_bar.report(now, error.to_string(), true);
                }
            }
            TransportAction::Delete => {
                let _ = self.session.delete_selected();
            }
            TransportAction::ClearAutomation => {
                if let Some(track) = shared.selected() {
                    self.session.clear_automation(track);
                }
            }
            TransportAction::Arrange => self.leave_editor(),
        }
    }

    fn toggle_record(&mut self, now: f64) {
        let shared = &self.shared;
        if shared.record_requested() {
            shared.request_record(false);
        } else if shared.selected().is_some() {
            shared.request_record(true);
            shared.request_play(true);
        } else {
            self.project_bar
                .report(now, "Selecciona una pista para grabar", true);
        }
    }

    fn remove_selected_track(&mut self, now: f64) {
        let Some(track) = self.shared.selected() else {
            return;
        };
        if now > self.confirm_remove_until {
            self.confirm_remove_until = now + CONFIRM_SECONDS;
            return;
        }
        self.confirm_remove_until = 0.0;
        if self.view == View::Edit(track) {
            self.leave_editor();
        }
        if let Some(slot) = self.editors.get_mut(track.get()) {
            *slot = None;
        }
        if self.shared.slot(track).kind() == Some(TrackKind::Sampler)
            && let Some(loader) = self.loader(track)
        {
            // La ranura queda libre: su sample se suelta (en el hilo del cargador).
            loader.request(SampleRef::None);
        }
        session::remove_track(&self.shared, &mut self.session, track);
    }

    fn studio_key(&mut self, key: StudioKey, now: f64) {
        let action = match key {
            StudioKey::TogglePlay => TransportAction::TogglePlay,
            StudioKey::ToggleRecord => TransportAction::ToggleRecord,
            StudioKey::ReturnToStart => TransportAction::ReturnToStart,
            StudioKey::Undo => TransportAction::Undo,
            StudioKey::Redo => TransportAction::Redo,
            StudioKey::Duplicate => TransportAction::Duplicate,
            StudioKey::Delete => TransportAction::Delete,
        };
        self.transport_action(action, now);
    }

    // --- teclado ---

    fn handle_keyboard(&mut self, ui: &Ui, now: f64) {
        let (events, focused) =
            ui.input(|i| (i.events.clone(), i.viewport().focused.unwrap_or(true)));
        if self.focused && !focused {
            self.send(NoteEvent::AllNotesOff);
            self.keyboard.release_all();
        }
        self.focused = focused;
        if ui.ctx().text_edit_focused() || self.project_bar.is_editing() {
            return;
        }
        let arrange = self.view == View::Arrange;
        for event in events {
            let Event::Key {
                key,
                physical_key,
                pressed,
                repeat,
                modifiers,
            } = event
            else {
                continue;
            };
            let key = physical_key.unwrap_or(key);
            if pressed
                && !repeat
                && let Some(action) = shortcut(key, modifiers, arrange)
            {
                self.studio_key(action, now);
                continue;
            }
            if arrange && !repeat && !modifiers.command && !is_reserved(key, modifiers) {
                self.note_key(key, pressed);
            }
        }
    }

    fn note_key(&mut self, key: egui::Key, pressed: bool) {
        let kind = self
            .shared
            .selected()
            .and_then(|t| self.shared.slot(t).kind());
        match kind {
            Some(TrackKind::Sinte | TrackKind::Sampler | TrackKind::Singer) => {
                match self.keyboard.on_key(key, pressed) {
                    Some(KeyAction::NoteOn(note)) => {
                        self.send(NoteEvent::note_on(note, KEYBOARD_VELOCITY));
                    }
                    Some(KeyAction::NoteOff(note)) => self.send(NoteEvent::NoteOff { note }),
                    _ => {}
                }
            }
            Some(TrackKind::Drums) if pressed => {
                if let Some(crate::drums::keys::KeyAction::Hit(track)) =
                    crate::drums::keys::action_for(key)
                {
                    let note = Note::new(track.gm_note()).unwrap_or(Note::LOWEST);
                    self.send(NoteEvent::note_on(note, DRUM_SEQ_VELOCITY));
                }
            }
            _ => {}
        }
    }

    // --- vista EDIT ---

    fn build_editor(&mut self, track: TrackIndex, kind: TrackKind) -> Editor {
        let slot = self.shared.slot(track);
        let notes: Box<dyn NoteSink + Send> = Box::new(self.notes.clone());
        let loader = self
            .loader(track)
            .map_or_else(|| Arc::new(SampleLoader::detached()), Arc::clone);
        match kind {
            TrackKind::Sinte => Editor::Sinte(Box::new(SinteApp::new(GuiContext {
                params: Arc::clone(&slot.synth),
                notes,
                metrics: Arc::clone(&slot.metrics),
                audio_device: self.audio_device.clone(),
                midi_port: self.midi_port.clone(),
                screenshot: None,
                presets: self.libraries.synth.clone(),
            }))),
            TrackKind::Drums => Editor::Drums(Box::new(DrumsApp::new(DrumsContext {
                shared: Arc::clone(&slot.drums),
                notes,
                audio_device: self.audio_device.clone(),
                midi_port: self.midi_port.clone(),
                screenshot: None,
                host_transport: true,
                presets: self.libraries.drums.clone(),
            }))),
            TrackKind::Sampler => Editor::Sampler(Box::new(SamplerApp::new(SamplerContext {
                shared: Arc::clone(&slot.sampler),
                browser_files: self.browser_files.as_ref().map(|make| make(&loader)),
                loader,
                notes,
                audio_device: self.audio_device.clone(),
                midi_port: self.midi_port.clone(),
                screenshot: None,
                presets: self.libraries.sampler.clone(),
                accept_drops: true,
            }))),
            TrackKind::Singer => Editor::Singer(Box::new(SingerApp::new(SingerContext {
                shared: Arc::clone(&slot.singer),
                lyrics: self.lyrics.get_mut(track.get()).and_then(Option::take),
                notes,
                audio_device: self.audio_device.clone(),
                midi_port: self.midi_port.clone(),
                screenshot: None,
                presets: self.libraries.singer.clone(),
                lyric: String::new(),
            }))),
        }
    }

    /// Clip de `track` cuya letra edita la vista EDIT: el seleccionado si es de la pista, si no
    /// el primero de la pista.
    fn lyric_clip_of(&self, track: TrackIndex) -> Option<usize> {
        let clips = self.session.arrangement().clips();
        self.session
            .selected()
            .filter(|i| clips.get(*i).is_some_and(|c| c.track() == track))
            .or_else(|| clips.iter().position(|c| c.track() == track))
    }

    /// Lleva la letra del clip al editor VOZ y los cambios del editor al clip (deshacible).
    fn sync_lyric(&mut self, track: TrackIndex) {
        let clip = self.lyric_clip_of(track);
        let Some(Some((_, Editor::Singer(app)))) = self.editors.get_mut(track.get()) else {
            return;
        };
        if clip != self.lyric_clip {
            let text = clip
                .and_then(|i| self.session.arrangement().get(i))
                .and_then(|c| c.lyric().map(|l| l.as_str().to_owned()))
                .unwrap_or_default();
            app.set_lyric_text(&text);
            self.lyric_clip = clip;
            return;
        }
        if let (Some(change), Some(index)) = (app.take_lyric_change(), clip) {
            let _ = self.session.edit(|a| a.set_lyric(index, change));
        }
    }

    fn enter_editor(&mut self, track: TrackIndex) {
        let Some(kind) = self.shared.slot(track).kind() else {
            return;
        };
        let stale = self
            .editors
            .get(track.get())
            .is_none_or(|e| e.as_ref().map(|(k, _)| *k) != Some(kind));
        if stale {
            let editor = self.build_editor(track, kind);
            if let Some(slot) = self.editors.get_mut(track.get()) {
                *slot = Some((kind, editor));
            }
        }
        self.keyboard.release_all();
        self.send(NoteEvent::AllNotesOff);
        self.shared.select(Some(track));
        self.view = View::Edit(track);
    }

    fn leave_editor(&mut self) {
        if let View::Edit(track) = self.view
            && let Some(Some((_, editor))) = self.editors.get_mut(track.get())
        {
            editor.release();
        }
        self.view = View::Arrange;
    }

    fn release_editors(&mut self) {
        for (_, editor) in self.editors.iter_mut().flatten() {
            editor.release();
        }
    }

    fn show_editor(&mut self, ui: &mut Ui, layout: &Layout, track: TrackIndex) {
        if self.shared.slot(track).kind().is_none() {
            self.view = View::Arrange;
            return;
        }
        let rect = EDITOR.to_screen(layout);
        if let Some(Some((_, editor))) = self.editors.get_mut(track.get()) {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.set_clip_rect(rect);
                editor.show(ui);
            });
        }
        if self.shared.slot(track).kind() == Some(TrackKind::Singer) {
            self.sync_lyric(track);
        }
    }

    // --- dibujo ---

    fn update_meters(&mut self, dt: f32) {
        let state = self.shared.metrics.state();
        for (track, meter) in TrackIndex::all().zip(self.meters.iter_mut()) {
            let slot = self.shared.slot(track);
            slot.metrics.set_state(state);
            meter.update(slot.take_peak(), dt);
        }
        if let Some(master) = self.meters.last_mut() {
            master.update(self.shared.metrics.take_output_peak(), dt);
        }
    }

    fn transport_view(&self, now: f64) -> TransportView {
        let shared = &self.shared;
        TransportView {
            playing: shared.is_playing() || shared.play_requested(),
            recording: shared.is_recording() || shared.record_requested(),
            position: shared.position(),
            can_add: shared.first_free().is_some(),
            has_track: shared.selected().is_some(),
            confirm_remove: now <= self.confirm_remove_until,
            can_undo: self.session.can_undo(),
            can_redo: self.session.can_redo(),
            has_clip: self.session.selected().is_some(),
            has_automation: shared.selected().is_some_and(|t| {
                self.session
                    .arrangement()
                    .lanes()
                    .iter()
                    .any(|l| l.track == t)
            }),
            editing: self.view != View::Arrange,
        }
    }

    fn show_header(&mut self, ui: &mut Ui, layout: &Layout, now: f64) {
        let status = header::Status {
            audio_device: self.audio_device.as_deref(),
            stream: self.shared.metrics.state(),
            midi_port: self.midi_port.as_deref(),
            metrics: self.shared.metrics.snapshot(),
        };
        header::show_at(ui.painter(), layout, &status, BRAND, CANVAS_W, STATUS_X);
        let name = self.project_name.clone();
        let exporting = self.export_rx.is_some();
        if let Some(action) =
            self.project_bar
                .show(ui, layout, name.as_deref(), self.dirty, exporting)
        {
            self.project_action(action, now);
        }
    }

    fn show_arrange(&mut self, ui: &Ui, layout: &Layout) {
        let playback = Playback {
            position: self.shared.position(),
            take: self.session.take(),
        };
        let action = tracks::show(
            ui,
            layout,
            &self.shared,
            &mut self.session,
            &mut self.arrange,
            playback,
        );
        match action {
            Some(ArrangeAction::Edit(track)) => self.enter_editor(track),
            Some(ArrangeAction::Locate(tick)) => self.shared.request_locate(tick),
            None => {}
        }
        mixer::show(ui, layout, &self.shared, &self.meters);
    }

    /// Dibuja un frame del estudio y atiende su entrada.
    pub fn show(&mut self, ui: &mut Ui) {
        let (now, dt) = ui.input(|i| (i.time, i.stable_dt));
        self.drain_recorder(now);
        if let Err(error) = self.session.sample_automation(&self.shared) {
            self.project_bar.report(now, error.to_string(), true);
        }
        self.session.sync_song(&mut self.songs);
        self.poll_export(now);
        self.handle_keyboard(ui, now);
        self.update_meters(dt);
        if self.shared.is_playing() {
            self.arrange.follow(self.shared.position());
        }

        let layout = Layout::fit_canvas(ui.max_rect(), CANVAS_W, CANVAS_H);
        ui.painter().rect_filled(ui.max_rect(), 0.0, BG);
        self.show_header(ui, &layout, now);
        if let Some(action) = transport::show(ui, &layout, &self.shared, self.transport_view(now)) {
            self.transport_action(action, now);
        }
        match self.view {
            View::Arrange => self.show_arrange(ui, &layout),
            View::Edit(track) => self.show_editor(ui, &layout, track),
        }
        self.check_dirty(now);

        let moving = self.shared.is_playing() || self.shared.metrics.snapshot().active_voices > 0;
        let meters = self.meters.iter().any(MeterBallistics::is_visible);
        ui.ctx()
            .request_repaint_after(refresh_period(u8::from(moving), meters));
        if let Some(plan) = &mut self.screenshot {
            plan.tick(ui.ctx());
        }
    }

    /// Nombre visible de la pista seleccionada (para tests y accesibilidad).
    pub fn selected_name(&self) -> Option<String> {
        let track = self.shared.selected()?;
        Some(track_name(track, self.shared.slot(track).kind()?))
    }
}

#[cfg(feature = "standalone")]
impl eframe::App for StudioApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::super::panels::{mixer, tracks, transport};
    use super::super::project_bar;
    use crate::layout::studio::{ARRANGE, HEADER, MIXER, TRANSPORT};
    use crate::layout::{DesignRect, MIN_HIT_SIZE};
    use crate::panels::Hit;
    use sinte_core::studio::StudioParamId;

    fn all_hits() -> Vec<(DesignRect, Vec<Hit>)> {
        vec![
            (HEADER, project_bar::hit_rects()),
            (TRANSPORT, transport::hit_rects()),
            (ARRANGE, tracks::hit_rects()),
            (MIXER, mixer::hit_rects()),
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
        for id in StudioParamId::ALL {
            let count = names.iter().filter(|n| **n == id.key()).count();
            assert_eq!(count, 1, "{}", id.key());
        }
    }

    #[test]
    fn shared_sink_forwards_to_the_queue() {
        use sinte_core::{EngineMetrics, NoteEvent, NoteSink, event_queue};
        let (tx, mut rx) = event_queue(4, std::sync::Arc::new(EngineMetrics::new()));
        let mut a = super::SharedSink::new(Box::new(tx));
        let mut b = a.clone();
        a.send(NoteEvent::AllNotesOff).unwrap();
        b.send(NoteEvent::AllNotesOff).unwrap();
        assert_eq!(rx.pop(), Some(NoteEvent::AllNotesOff));
        assert_eq!(rx.pop(), Some(NoteEvent::AllNotesOff));
    }
}
