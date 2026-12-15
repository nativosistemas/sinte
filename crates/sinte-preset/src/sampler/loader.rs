//! Carga de samples fuera del hilo de audio (`SampleLoader`, research R4).
//!
//! Es el único productor de swaps de un motor. Las cargas de la GUI van a un hilo
//! `sample-loader` (no bloquean el repintado); el render, el estado del plugin y los proyectos
//! usan `load_now`. El mismo hilo vacía la cola de retiro cada `SAMPLE_RETIRE_POLL_MS`, así que el
//! último `drop` de un sample nunca ocurre en el hilo de audio.

use super::factory::FactorySample;
use super::format::SamplerPreset;
use super::overview::SampleOverview;
use super::wav::{display_name, load_factory, read_path, read_wav};
use sinte_core::ParamStoreOf;
use sinte_core::constants::{
    BROWSER_SAMPLE_SLOTS, MAX_BROWSER_SAMPLE_NAME_BYTES, SAMPLE_RETIRE_POLL_MS,
};
use sinte_core::sampler::{
    Channels, SampleBuffer, SampleError, SampleErrorKind, SampleLink, SampleSwap, SamplerParamId,
};
use std::collections::VecDeque;
use std::io::Cursor;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;
// En wasm32 `std::time::Instant::now` entra en pánico; `web_time` usa `performance.now()` y en
// nativo es `std::time::Instant` (spec 017).
use web_time::Instant;

/// De dónde viene un sample (lo que se guarda en presets, estado y proyectos).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SampleRef {
    /// Sin sample.
    #[default]
    None,
    /// Archivo en disco: ruta absoluta en UTF-8.
    Path(String),
    /// Sample de fábrica incrustado en el binario.
    Factory(FactorySample),
    /// Archivo que se cargó en el navegador (spec 017): solo su nombre, saneado con
    /// [`browser_sample_name`]. Su audio vive en memoria durante la sesión; fuera de ella (otra
    /// sesión, escritorio, plugin) es un sample que falta.
    Browser(String),
}

/// Nombre de un archivo cargado en el navegador tal como se guarda en un preset: solo el nombre
/// (sin carpetas), sin caracteres de control y como mucho `MAX_BROWSER_SAMPLE_NAME_BYTES`; si no
/// queda nada, `sample.wav`.
pub fn browser_sample_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or_default();
    let mut name = String::new();
    for c in base.chars().filter(|c| !c.is_control()) {
        if name.len() + c.len_utf8() > MAX_BROWSER_SAMPLE_NAME_BYTES {
            break;
        }
        name.push(c);
    }
    if name.trim().is_empty() {
        "sample.wav".to_owned()
    } else {
        name
    }
}

/// `true` si `name` es un nombre que [`browser_sample_name`] puede producir (lo que acepta un
/// preset en `{"browser": …}`).
pub fn is_browser_sample_name(name: &str) -> bool {
    browser_sample_name(name) == name
}

/// Quién pidió la carga (campo `origin` de los logs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadOrigin {
    /// Panel (LOAD o arrastrar y soltar).
    Gui,
    /// Al aplicar un preset.
    Preset,
    /// Estado del plugin.
    State,
    /// Proyecto del Studio.
    Project,
    /// Línea de comandos.
    Cli,
}

impl LoadOrigin {
    /// Nombre estable para los logs.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gui => "gui",
            Self::Preset => "preset",
            Self::State => "state",
            Self::Project => "project",
            Self::Cli => "cli",
        }
    }
}

/// Lo que el panel muestra de un sample cargado.
#[derive(Debug, Clone, PartialEq)]
pub struct SampleInfo {
    /// Identificador creciente de la carga (el motor lo publica cuando suena).
    pub id: u64,
    /// De dónde viene.
    pub source: SampleRef,
    /// Nombre del archivo, sin la ruta.
    pub display_name: String,
    /// Frames.
    pub frames: u32,
    /// Duración en segundos.
    pub duration_s: f64,
    /// Canales.
    pub channels: Channels,
    /// Frecuencia del archivo.
    pub sample_rate_hz: u32,
    /// Forma de onda resumida.
    pub overview: SampleOverview,
}

/// Estado de la carga, para el panel.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum SampleStatus {
    /// Sin sample.
    #[default]
    Empty,
    /// Cargando.
    Loading,
    /// Cargado y enviado al motor.
    Ready(SampleInfo),
    /// Rechazado: el sample anterior sigue sonando.
    Failed {
        /// Nombre del archivo.
        name: String,
        /// Mensaje para el usuario.
        reason: String,
    },
    /// El archivo no existe.
    Missing {
        /// Nombre del archivo.
        name: String,
    },
}

/// Sample decodificado y su información.
#[derive(Debug, Clone)]
pub struct LoadedSample {
    /// Audio.
    pub buffer: Arc<SampleBuffer>,
    /// Información.
    pub info: SampleInfo,
}

/// Lee un WAV de disco y prepara su información (`id` lo pone quien llama).
///
/// # Errors
/// [`SampleError`] si el archivo no se puede usar.
pub fn load_path(path: &Path, id: u64) -> Result<LoadedSample, SampleError> {
    let source = match path.to_str() {
        Some(text) => SampleRef::Path(text.to_owned()),
        None => {
            return Err(SampleError::new(
                display_name(path),
                SampleErrorKind::PathNotUtf8,
            ));
        }
    };
    let buffer = read_path(path)?;
    Ok(loaded(buffer, id, source, display_name(path)))
}

/// Decodifica un sample de fábrica y prepara su información.
///
/// # Errors
/// [`SampleError`] solo si el WAV incrustado estuviera dañado (lo comprueban los tests).
pub fn load_factory_sample(sample: FactorySample, id: u64) -> Result<LoadedSample, SampleError> {
    let buffer = load_factory(sample)?;
    Ok(loaded(
        buffer,
        id,
        SampleRef::Factory(sample),
        sample.file_name().to_owned(),
    ))
}

fn loaded(buffer: SampleBuffer, id: u64, source: SampleRef, name: String) -> LoadedSample {
    loaded_shared(Arc::new(buffer), id, source, name)
}

fn loaded_shared(
    buffer: Arc<SampleBuffer>,
    id: u64,
    source: SampleRef,
    name: String,
) -> LoadedSample {
    let info = SampleInfo {
        id,
        source,
        display_name: name,
        frames: buffer.frames(),
        duration_s: f64::from(buffer.frames()) / f64::from(buffer.sample_rate_hz()),
        channels: buffer.channels(),
        sample_rate_hz: buffer.sample_rate_hz(),
        overview: SampleOverview::of(&buffer),
    };
    LoadedSample { buffer, info }
}

/// Estado compartido entre el hilo `sample-loader` y quien usa el cargador.
#[derive(Debug)]
struct Inner {
    link: Mutex<Option<SampleLink>>,
    current_id: AtomicU64,
    pending: Mutex<Option<SampleSwap>>,
    status: Mutex<SampleStatus>,
    current: Mutex<Option<Arc<SampleBuffer>>>,
    /// Referencia del sample del sonido actual (lo que se guarda en un preset).
    source: Mutex<SampleRef>,
    next_id: AtomicU64,
    /// Samples cargados en el navegador durante la sesión, del más antiguo al más nuevo.
    browser: Mutex<VecDeque<(String, Arc<SampleBuffer>)>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Inner {
    /// Vacía la cola de retiro: el último `drop` ocurre en este hilo.
    fn drain_retired(&self) {
        let mut link = lock(&self.link);
        if let Some(link) = link.as_mut() {
            while let Ok(old) = link.retired.pop() {
                drop(old);
            }
        }
    }

    /// Intenta entregar el swap pendiente (gana el último).
    fn flush(&self) {
        let mut pending = lock(&self.pending);
        let mut link = lock(&self.link);
        let Some(link) = link.as_mut() else {
            // Sin motor todavía: el swap espera a `attach`.
            return;
        };
        if let Some(swap) = pending.take()
            && let Err(rtrb::PushError::Full(swap)) = link.swaps.push(swap)
        {
            tracing::debug!(event = "sample_swap_pending", queued = 1);
            *pending = Some(swap);
        }
    }

    fn send(&self, buffer: Option<Arc<SampleBuffer>>, id: u64) {
        {
            // Sample e id cambian juntos (`current_sample` los lee con el mismo cerrojo).
            let mut current = lock(&self.current);
            current.clone_from(&buffer);
            self.current_id.store(id, Ordering::Relaxed);
        }
        // Un swap anterior que aún no entró se sustituye (y se suelta aquí, no en el audio).
        *lock(&self.pending) = Some(SampleSwap { buffer, id });
        self.drain_retired();
        self.flush();
    }

    /// Estado y logs de una carga fallida.
    fn fail(&self, source: &SampleRef, origin: LoadOrigin, error: &SampleError) {
        let status = if error.kind == SampleErrorKind::NotFound {
            tracing::warn!(
                event = "sample_missing",
                name = error.name.as_str(),
                origin = origin.as_str()
            );
            SampleStatus::Missing {
                name: error.name.clone(),
            }
        } else {
            tracing::warn!(
                event = "sample_rejected",
                name = error.name.as_str(),
                reason = ?error.kind,
                origin = origin.as_str()
            );
            SampleStatus::Failed {
                name: error.name.clone(),
                reason: error.to_string(),
            }
        };
        // FR-1463: un preset, estado o proyecto cuyo sample falla no conserva el sample
        // anterior (sonaría con parámetros que no son los suyos): queda en silencio.
        if matches!(
            origin,
            LoadOrigin::Preset | LoadOrigin::State | LoadOrigin::Project
        ) {
            self.unload();
            // La referencia del preset se conserva: guardarlo no la pierde.
            lock(&self.source).clone_from(source);
        }
        *lock(&self.status) = status;
    }

    fn unload(&self) {
        *lock(&self.source) = SampleRef::None;
        self.send(None, 0);
        *lock(&self.status) = SampleStatus::Empty;
        tracing::info!(event = "sample_unloaded", id = 0);
    }

    /// Sample del navegador guardado en la sesión con ese nombre.
    fn browser_sample(&self, name: &str) -> Option<Arc<SampleBuffer>> {
        lock(&self.browser)
            .iter()
            .find(|(stored, _)| stored == name)
            .map(|(_, buffer)| Arc::clone(buffer))
    }

    /// Guarda un sample del navegador; el del mismo nombre se sustituye y, si no caben, se
    /// olvida el más antiguo (`BROWSER_SAMPLE_SLOTS`).
    fn keep_browser_sample(&self, name: &str, buffer: Arc<SampleBuffer>) {
        let mut slots = lock(&self.browser);
        slots.retain(|(stored, _)| stored != name);
        slots.push_back((name.to_owned(), buffer));
        while slots.len() > BROWSER_SAMPLE_SLOTS {
            slots.pop_front();
        }
    }

    fn load(&self, source: &SampleRef, origin: LoadOrigin) -> Result<SampleInfo, SampleError> {
        let started = Instant::now();
        if *source == SampleRef::None {
            self.unload();
            return Ok(empty_info());
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let result = match source {
            SampleRef::Path(path) => load_path(Path::new(path), id),
            SampleRef::Factory(sample) => load_factory_sample(*sample, id),
            SampleRef::Browser(name) => self.browser_sample(name).map_or_else(
                || Err(SampleError::new(name.as_str(), SampleErrorKind::NotFound)),
                |buffer| Ok(loaded_shared(buffer, id, source.clone(), name.clone())),
            ),
            SampleRef::None => return Ok(empty_info()),
        };
        match result {
            Ok(sample) => {
                tracing::info!(
                    event = "sample_loaded",
                    id,
                    name = sample.info.display_name.as_str(),
                    frames = sample.info.frames,
                    channels = sample.info.channels.count(),
                    sample_rate = sample.info.sample_rate_hz,
                    elapsed_ms = started.elapsed().as_millis(),
                    origin = origin.as_str()
                );
                self.send(Some(sample.buffer), id);
                lock(&self.source).clone_from(source);
                *lock(&self.status) = SampleStatus::Ready(sample.info.clone());
                Ok(sample.info)
            }
            Err(error) => {
                self.fail(source, origin, &error);
                Err(error)
            }
        }
    }
}

/// Información vacía (descarga).
fn empty_info() -> SampleInfo {
    SampleInfo {
        id: 0,
        source: SampleRef::None,
        display_name: String::new(),
        frames: 0,
        duration_s: 0.0,
        channels: Channels::Mono,
        sample_rate_hz: 0,
        overview: SampleOverview::default(),
    }
}

enum Command {
    Load(SampleRef, LoadOrigin),
    Stop,
}

/// Único productor de swaps de un motor. Vive en el lado no-RT (app, plugin, Studio).
#[derive(Debug)]
pub struct SampleLoader {
    inner: Arc<Inner>,
    commands: Option<Sender<Command>>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Load(..) => "Load",
            Self::Stop => "Stop",
        })
    }
}

impl SampleLoader {
    /// Arranca el hilo `sample-loader` sobre el extremo no-RT de las colas del motor.
    pub fn new(link: SampleLink) -> Self {
        let loader = Self::detached();
        loader.attach(link);
        loader
    }

    /// Cargador sin motor todavía (el motor se crea al arrancar el audio): las cargas se
    /// guardan y el sample actual se entrega en [`Self::attach`].
    pub fn detached() -> Self {
        let inner = Arc::new(Inner {
            link: Mutex::new(None),
            current_id: AtomicU64::new(0),
            pending: Mutex::new(None),
            status: Mutex::new(SampleStatus::Empty),
            current: Mutex::new(None),
            source: Mutex::new(SampleRef::None),
            next_id: AtomicU64::new(1),
            browser: Mutex::new(VecDeque::new()),
        });
        let (tx, rx) = mpsc::channel::<Command>();
        let worker = Arc::clone(&inner);
        let thread = std::thread::Builder::new()
            .name("sample-loader".into())
            .spawn(move || {
                let poll = Duration::from_millis(SAMPLE_RETIRE_POLL_MS);
                loop {
                    match rx.recv_timeout(poll) {
                        Ok(Command::Load(mut source, mut origin)) => {
                            // Si se acumulan cargas, gana la última.
                            let mut stop = false;
                            while let Ok(next) = rx.try_recv() {
                                match next {
                                    Command::Load(newer, by) => {
                                        source = newer;
                                        origin = by;
                                    }
                                    Command::Stop => stop = true,
                                }
                            }
                            let _ = worker.load(&source, origin);
                            if stop {
                                break;
                            }
                        }
                        Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                    worker.drain_retired();
                    worker.flush();
                }
            })
            .ok();
        Self {
            inner,
            commands: thread.as_ref().map(|_| tx),
            thread,
        }
    }

    /// Conecta (o reconecta) el motor: el sample actual se le envía por la cola.
    pub fn attach(&self, link: SampleLink) {
        *lock(&self.inner.link) = Some(link);
        let buffer = lock(&self.inner.current).clone();
        let id = self.inner.current_id.load(Ordering::Relaxed);
        *lock(&self.inner.pending) = Some(SampleSwap { buffer, id });
        self.inner.flush();
    }

    /// Conecta un motor creado ya con el sample `id` (de [`Self::current_sample`]): no se le
    /// reenvía ese sample (un swap haría un fundido de las voces). Un swap más nuevo pendiente
    /// sí se entrega.
    pub fn attach_synced(&self, link: SampleLink, id: u64) {
        *lock(&self.inner.link) = Some(link);
        {
            let mut pending = lock(&self.inner.pending);
            if pending.as_ref().is_some_and(|swap| swap.id == id) {
                *pending = None;
            }
        }
        self.inner.flush();
    }

    /// Pide una carga sin bloquear (GUI). El resultado se ve en [`Self::status`].
    pub fn request(&self, source: SampleRef) {
        self.request_from(source, LoadOrigin::Gui);
    }

    fn request_from(&self, source: SampleRef, origin: LoadOrigin) {
        *lock(&self.inner.status) = SampleStatus::Loading;
        if origin == LoadOrigin::Preset {
            // El sonido ya es el del preset aunque su sample siga cargándose.
            lock(&self.inner.source).clone_from(&source);
        }
        let unsent = match &self.commands {
            Some(tx) => tx
                .send(Command::Load(source, origin))
                .err()
                .map(|e| match e.0 {
                    Command::Load(source, _) => source,
                    Command::Stop => SampleRef::None,
                }),
            None => Some(source),
        };
        if let Some(source) = unsent {
            // Sin hilo: se carga aquí mismo.
            let _ = self.inner.load(&source, origin);
        }
    }

    /// Aplica un preset desde la GUI: los parámetros ya, el sample en segundo plano. Si el
    /// sample falla, el sampler queda en silencio con el estado `Missing`/`Failed` (FR-1463).
    pub fn apply_preset(&self, preset: &SamplerPreset, params: &ParamStoreOf<SamplerParamId>) {
        preset.apply(params);
        self.request_from(preset.sample.clone(), LoadOrigin::Preset);
    }

    /// Aplica un preset en el hilo que llama (render, estado del plugin, proyectos).
    ///
    /// # Errors
    /// [`SampleError`] si el sample no se puede cargar: los parámetros quedan aplicados y el
    /// sampler en silencio (FR-1463).
    pub fn apply_preset_now(
        &self,
        preset: &SamplerPreset,
        params: &ParamStoreOf<SamplerParamId>,
        origin: LoadOrigin,
    ) -> Result<SampleInfo, SampleError> {
        preset.apply(params);
        self.inner.load(&preset.sample, origin)
    }

    /// Carga ya, en el hilo que llama (render, estado del plugin, proyectos).
    ///
    /// # Errors
    /// [`SampleError`] si el archivo no se puede usar; el sample anterior sigue sonando.
    pub fn load_now(
        &self,
        source: &SampleRef,
        origin: LoadOrigin,
    ) -> Result<SampleInfo, SampleError> {
        self.inner.load(source, origin)
    }

    /// Carga ya un WAV que el navegador leyó (botón LOAD o arrastrar y soltar en la versión
    /// web, spec 017): lo valida como un archivo de disco, lo guarda en la sesión con su nombre
    /// saneado y lo hace sonar como [`SampleRef::Browser`].
    ///
    /// # Errors
    /// [`SampleError`] si los bytes no son un WAV que se pueda usar; el sample anterior sigue
    /// sonando.
    pub fn load_bytes(
        &self,
        raw_name: &str,
        bytes: &[u8],
        origin: LoadOrigin,
    ) -> Result<SampleInfo, SampleError> {
        let name = browser_sample_name(raw_name);
        let source = SampleRef::Browser(name.clone());
        let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        match read_wav(Cursor::new(bytes), len, &name) {
            Ok(buffer) => {
                self.inner.keep_browser_sample(&name, Arc::new(buffer));
                self.inner.load(&source, origin)
            }
            Err(error) => {
                self.inner.fail(&source, origin, &error);
                Err(error)
            }
        }
    }

    /// Registra que un archivo del navegador no se pudo usar sin llegar a leerlo (demasiado
    /// grande para leerlo entero, o el navegador no lo pudo leer). El sample anterior sigue
    /// sonando.
    pub fn fail_browser(
        &self,
        raw_name: &str,
        kind: SampleErrorKind,
        origin: LoadOrigin,
    ) -> SampleError {
        let name = browser_sample_name(raw_name);
        let error = SampleError::new(&name, kind);
        self.inner.fail(&SampleRef::Browser(name), origin, &error);
        error
    }

    /// Marca que se está leyendo un archivo del navegador (la lectura es asíncrona).
    pub fn mark_loading(&self) {
        *lock(&self.inner.status) = SampleStatus::Loading;
    }

    /// Estado para el panel.
    pub fn status(&self) -> SampleStatus {
        lock(&self.inner.status).clone()
    }

    /// Referencia del sample del sonido actual: la del último sample cargado o, si falló el
    /// de un preset, la del preset (FR-1463).
    pub fn source(&self) -> SampleRef {
        lock(&self.inner.source).clone()
    }

    /// Último sample cargado y el id de su carga (para crear un motor nuevo ya con él).
    pub fn current_sample(&self) -> (Option<Arc<SampleBuffer>>, u64) {
        let buffer = lock(&self.inner.current);
        (
            buffer.clone(),
            self.inner.current_id.load(Ordering::Relaxed),
        )
    }

    /// Último sample cargado (para reconstruir el motor al cambiar de frecuencia).
    pub fn current(&self) -> Option<Arc<SampleBuffer>> {
        lock(&self.inner.current).clone()
    }

    /// Vacía la cola de retiro y reintenta el swap pendiente (también lo hace el hilo).
    pub fn service(&self) {
        self.inner.drain_retired();
        self.inner.flush();
    }
}

impl Drop for SampleLoader {
    fn drop(&mut self) {
        if let Some(tx) = self.commands.take() {
            let _ = tx.send(Command::Stop);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::sampler::{Sampler, SamplerShared};
    use sinte_core::{EngineMetrics, SampleRate, StereoFrame};
    use std::fs;

    fn wav(path: &Path, frames: usize) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for _ in 0..frames {
            w.write_sample(1_000_i16).unwrap();
        }
        w.finalize().unwrap();
    }

    fn engine() -> (Sampler, SampleLink, Arc<SamplerShared>) {
        let shared = Arc::new(SamplerShared::new(Arc::new(EngineMetrics::new())));
        let (s, link) = Sampler::new(SampleRate::for_render(48_000).unwrap(), Arc::clone(&shared));
        (s, link, shared)
    }

    fn render(s: &mut Sampler) {
        let mut out = [StereoFrame::SILENCE; 64];
        s.render(&mut out);
    }

    fn path_ref(path: &Path) -> SampleRef {
        SampleRef::Path(path.to_str().unwrap().to_owned())
    }

    /// Espera (máximo 2 s) a que se cumpla `done`.
    fn wait_for(mut done: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if done() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    /// Bytes de un WAV mono de 16 bits con `frames` muestras.
    fn wav_bytes(frames: usize) -> Vec<u8> {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut cursor = std::io::Cursor::new(Vec::new());
        let mut w = hound::WavWriter::new(&mut cursor, spec).unwrap();
        for _ in 0..frames {
            w.write_sample(1_000_i16).unwrap();
        }
        w.finalize().unwrap();
        cursor.into_inner()
    }

    #[test]
    fn browser_names_keep_only_the_file_name() {
        assert_eq!(browser_sample_name("voz.wav"), "voz.wav");
        assert_eq!(browser_sample_name("C:\\a\\b.wav"), "b.wav");
        assert_eq!(browser_sample_name("/x/y/c.wav"), "c.wav");
        assert_eq!(browser_sample_name("a\u{7}b.wav"), "ab.wav");
        assert_eq!(browser_sample_name(""), "sample.wav");
        assert_eq!(browser_sample_name("carpeta/"), "sample.wav");
        let long = "ñ".repeat(MAX_BROWSER_SAMPLE_NAME_BYTES);
        let cut = browser_sample_name(&long);
        assert!(cut.len() <= MAX_BROWSER_SAMPLE_NAME_BYTES && cut.starts_with('ñ'));
        assert!(is_browser_sample_name("voz.wav"));
        assert!(!is_browser_sample_name("a/voz.wav"));
        assert!(!is_browser_sample_name(""));
    }

    #[test]
    fn browser_bytes_load_and_stay_in_the_session() {
        let (mut s, link, shared) = engine();
        let loader = SampleLoader::new(link);
        let info = loader
            .load_bytes("/fake/voz.wav", &wav_bytes(480), LoadOrigin::Gui)
            .unwrap();
        assert_eq!(info.display_name, "voz.wav");
        assert_eq!(info.source, SampleRef::Browser("voz.wav".to_owned()));
        assert_eq!(info.frames, 480);
        render(&mut s);
        assert_eq!(shared.active_sample_id(), info.id);
        assert_eq!(loader.source(), SampleRef::Browser("voz.wav".to_owned()));
        // Un preset que lo nombra lo vuelve a encontrar en la sesión.
        let again = loader
            .load_now(
                &SampleRef::Browser("voz.wav".to_owned()),
                LoadOrigin::Preset,
            )
            .unwrap();
        assert!(again.id > info.id);
        assert_eq!(again.frames, 480);
    }

    #[test]
    fn browser_samples_outside_the_session_are_missing() {
        let (_s, link, _) = engine();
        let loader = SampleLoader::new(link);
        let source = SampleRef::Browser("voz.wav".to_owned());
        let error = loader.load_now(&source, LoadOrigin::Preset).unwrap_err();
        assert_eq!(error.kind, SampleErrorKind::NotFound);
        assert!(matches!(loader.status(), SampleStatus::Missing { name } if name == "voz.wav"));
        // FR-1463: el preset conserva su referencia aunque el sample falte.
        assert_eq!(loader.source(), source);
    }

    #[test]
    fn broken_browser_bytes_keep_the_previous_sample() {
        let (_s, link, _) = engine();
        let loader = SampleLoader::new(link);
        let good = loader
            .load_bytes("a.wav", &wav_bytes(48), LoadOrigin::Gui)
            .unwrap();
        let error = loader
            .load_bytes("b.wav", b"no es un wav", LoadOrigin::Gui)
            .unwrap_err();
        assert_eq!(error.name, "b.wav");
        assert!(matches!(loader.status(), SampleStatus::Failed { name, .. } if name == "b.wav"));
        assert_eq!(loader.source(), good.source);
        assert!(loader.current().is_some());
    }

    #[test]
    fn browser_files_that_cannot_be_read_fail_without_losing_the_sample() {
        let (_s, link, _) = engine();
        let loader = SampleLoader::new(link);
        let good = loader
            .load_bytes("a.wav", &wav_bytes(48), LoadOrigin::Gui)
            .unwrap();
        loader.mark_loading();
        assert!(matches!(loader.status(), SampleStatus::Loading));
        let error = loader.fail_browser("x/grande.wav", SampleErrorKind::TooLarge, LoadOrigin::Gui);
        assert_eq!(error.name, "grande.wav");
        assert_eq!(error.kind, SampleErrorKind::TooLarge);
        assert!(
            matches!(loader.status(), SampleStatus::Failed { name, .. } if name == "grande.wav")
        );
        assert_eq!(loader.source(), good.source);
    }

    #[test]
    fn the_session_keeps_only_the_newest_browser_samples() {
        let (_s, link, _) = engine();
        let loader = SampleLoader::new(link);
        let names: Vec<String> = (0..=BROWSER_SAMPLE_SLOTS)
            .map(|i| format!("{i}.wav"))
            .collect();
        for name in &names {
            loader
                .load_bytes(name, &wav_bytes(16), LoadOrigin::Gui)
                .unwrap();
        }
        let oldest = SampleRef::Browser(names[0].clone());
        let newest = SampleRef::Browser(names[BROWSER_SAMPLE_SLOTS].clone());
        assert!(loader.load_now(&oldest, LoadOrigin::Gui).is_err());
        assert!(loader.load_now(&newest, LoadOrigin::Gui).is_ok());
    }

    #[test]
    fn load_now_queues_the_swap_with_growing_ids() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pad.wav");
        wav(&path, 480);
        let (mut s, link, shared) = engine();
        let loader = SampleLoader::new(link);
        let first = loader.load_now(&path_ref(&path), LoadOrigin::Cli).unwrap();
        let second = loader.load_now(&path_ref(&path), LoadOrigin::Cli).unwrap();
        assert!(second.id > first.id);
        assert_eq!(first.display_name, "pad.wav");
        assert_eq!(first.frames, 480);
        render(&mut s);
        render(&mut s);
        assert_eq!(shared.active_sample_id(), second.id);
        assert!(loader.current().is_some());
        assert!(matches!(loader.status(), SampleStatus::Ready(info) if info.id == second.id));
    }

    #[test]
    fn request_does_not_block_and_ends_ready() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        wav(&path, 4_800);
        let (_s, link, _) = engine();
        let loader = SampleLoader::new(link);
        loader.request(path_ref(&path));
        assert!(wait_for(|| matches!(
            loader.status(),
            SampleStatus::Ready(_)
        )));
    }

    #[test]
    fn errors_keep_the_previous_sample_and_report_missing_or_failed() {
        let dir = tempfile::tempdir().unwrap();
        let good = dir.path().join("good.wav");
        wav(&good, 100);
        let bad = dir.path().join("bad.wav");
        fs::write(&bad, b"no soy un wav").unwrap();
        let (_s, link, _) = engine();
        let loader = SampleLoader::new(link);
        loader.load_now(&path_ref(&good), LoadOrigin::Cli).unwrap();
        let kept = loader.current().unwrap();
        assert!(loader.load_now(&path_ref(&bad), LoadOrigin::Cli).is_err());
        assert!(
            matches!(loader.status(), SampleStatus::Failed { ref name, .. } if name == "bad.wav")
        );
        assert!(Arc::ptr_eq(&loader.current().unwrap(), &kept));
        let missing = dir.path().join("nada.wav");
        assert!(
            loader
                .load_now(&path_ref(&missing), LoadOrigin::Cli)
                .is_err()
        );
        assert_eq!(
            loader.status(),
            SampleStatus::Missing {
                name: "nada.wav".into()
            }
        );
    }

    #[test]
    fn attach_synced_does_not_resend_what_the_engine_already_has() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        wav(&path, 4_800);
        let loader = SampleLoader::detached();
        loader
            .load_now(&path_ref(&path), LoadOrigin::State)
            .unwrap();
        let (buffer, id) = loader.current_sample();
        assert!(buffer.is_some() && id > 0);
        let (mut s, link, shared) = engine();
        s.set_sample_immediate(buffer, id);
        loader.attach_synced(link, id);
        s.handle_event(sinte_core::NoteEvent::NoteOn {
            note: sinte_core::Note::new(60).unwrap(),
            velocity: 100,
        });
        let mut out = [StereoFrame::SILENCE; 256];
        s.render(&mut out);
        assert_eq!(shared.active_sample_id(), id);
        // Sin swap redundante la nota no se apaga con un fundido al empezar.
        assert!(out[200..].iter().any(|f| f.l.abs() > 0.01));
    }

    #[test]
    fn a_preset_with_a_missing_sample_applies_params_and_unloads() {
        let dir = tempfile::tempdir().unwrap();
        let good = dir.path().join("good.wav");
        wav(&good, 4_800);
        let (mut s, link, shared) = engine();
        let loader = SampleLoader::new(link);
        loader.load_now(&path_ref(&good), LoadOrigin::Gui).unwrap();
        render(&mut s);
        let mut preset = SamplerPreset::defaults("Perdido");
        preset.set(SamplerParamId::Root, 48.0);
        preset.set(SamplerParamId::Mode, 1.0);
        preset.sample = path_ref(&dir.path().join("borrado.wav"));
        let result = loader.apply_preset_now(&preset, &shared.params, LoadOrigin::Preset);
        assert!(result.is_err());
        assert_eq!(
            loader.status(),
            SampleStatus::Missing {
                name: "borrado.wav".into()
            }
        );
        let applied = SamplerPreset::from_store("Perdido", &shared.params, preset.sample.clone());
        assert_eq!(applied, preset);
        assert!(loader.current().is_none(), "el sample anterior se descarga");
        assert_eq!(
            loader.source(),
            preset.sample,
            "la referencia del preset se conserva"
        );
        render(&mut s);
        assert_eq!(shared.active_sample_id(), 0);
        s.handle_event(sinte_core::NoteEvent::NoteOn {
            note: sinte_core::Note::new(60).unwrap(),
            velocity: 100,
        });
        let mut out = [StereoFrame::SILENCE; 256];
        s.render(&mut out);
        assert!(
            out.iter().all(|f| f.l.abs() < 1e-9 && f.r.abs() < 1e-9),
            "silencio"
        );
    }

    #[test]
    fn a_preset_in_the_background_ends_ready_with_its_factory_sample() {
        let (_s, link, shared) = engine();
        let loader = SampleLoader::new(link);
        let preset = crate::sampler::factory::sampler_factory("Warm Pad").unwrap();
        loader.apply_preset(&preset, &shared.params);
        assert_eq!(loader.source(), preset.sample);
        assert!(preset.matches(&SamplerParamId::ALL.map(|id| shared.params.get(id))));
        assert!(wait_for(|| matches!(
            loader.status(),
            SampleStatus::Ready(ref info)
                if info.source == SampleRef::Factory(FactorySample::Pad)
                    && info.display_name == "pad.wav"
        )));
    }

    #[test]
    fn an_invalid_request_keeps_the_sample_and_a_valid_one_recovers() {
        let dir = tempfile::tempdir().unwrap();
        let good = dir.path().join("good.wav");
        wav(&good, 100);
        let bad = dir.path().join("roto.wav");
        fs::write(&bad, b"RIFF").unwrap();
        let (mut s, link, shared) = engine();
        let loader = SampleLoader::new(link);
        let info = loader.load_now(&path_ref(&good), LoadOrigin::Cli).unwrap();
        render(&mut s);
        let kept = loader.current().unwrap();
        loader.request(path_ref(&bad));
        assert!(wait_for(|| matches!(
            loader.status(),
            SampleStatus::Failed { ref name, ref reason }
                if name == "roto.wav" && reason.contains("roto.wav")
        )));
        render(&mut s);
        assert!(Arc::ptr_eq(&loader.current().unwrap(), &kept));
        assert_eq!(shared.active_sample_id(), info.id);
        loader.request(path_ref(&good));
        assert!(wait_for(|| matches!(
            loader.status(),
            SampleStatus::Ready(ref ready) if ready.id > info.id
        )));
    }

    #[test]
    fn retired_samples_are_released_by_the_loader() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.wav"), dir.path().join("b.wav"));
        wav(&a, 100);
        wav(&b, 100);
        let (mut s, link, _) = engine();
        let loader = SampleLoader::new(link);
        loader.load_now(&path_ref(&a), LoadOrigin::Cli).unwrap();
        render(&mut s);
        let old = Arc::downgrade(&loader.current().unwrap());
        loader.load_now(&path_ref(&b), LoadOrigin::Cli).unwrap();
        render(&mut s);
        render(&mut s);
        // El motor devolvió el viejo por la cola de retiro y el hilo `sample-loader` lo suelta.
        assert!(wait_for(|| old.upgrade().is_none()));
    }

    #[test]
    fn a_detached_loader_delivers_the_current_sample_on_attach() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        wav(&path, 100);
        let loader = SampleLoader::detached();
        let info = loader.load_now(&path_ref(&path), LoadOrigin::Cli).unwrap();
        let (mut s, link, shared) = engine();
        loader.attach(link);
        render(&mut s);
        assert_eq!(shared.active_sample_id(), info.id);
    }

    #[test]
    fn unloading_goes_back_to_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        wav(&path, 100);
        let (_s, link, _) = engine();
        let loader = SampleLoader::new(link);
        loader.load_now(&path_ref(&path), LoadOrigin::Cli).unwrap();
        loader.load_now(&SampleRef::None, LoadOrigin::Cli).unwrap();
        assert_eq!(loader.status(), SampleStatus::Empty);
        assert!(loader.current().is_none());
    }
}
