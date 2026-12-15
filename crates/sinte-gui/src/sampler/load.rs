//! Carga de samples desde el panel (FR-1417): botón LOAD con el diálogo nativo (`rfd`, research
//! R8) y archivos soltados en la ventana. La carga en sí la hace `SampleLoader` en su hilo.
//! En el navegador no hay rutas: el panel entrega el archivo a un [`BrowserFiles`] (spec 017).

use sinte_preset::sampler::loader::{SampleLoader, SampleRef};
use std::path::{Path, PathBuf};

/// Destino de las peticiones de carga (el `SampleLoader`; un doble en las pruebas).
pub trait SampleRequests {
    /// Pide cargar `source` sin bloquear.
    fn request(&self, source: SampleRef);
}

impl SampleRequests for SampleLoader {
    fn request(&self, source: SampleRef) {
        Self::request(self, source);
    }
}

/// Archivos del navegador (spec 017): el panel no ve rutas ni lee el archivo; quien lo
/// implementa (la raíz web) lo lee de forma asíncrona y llama a `SampleLoader::load_bytes`.
pub trait BrowserFiles: Send {
    /// Botón LOAD: abre el selector de archivos del navegador.
    fn pick(&self);
    /// Se soltó `file` sobre el panel.
    fn dropped(&self, file: egui::DroppedFileHandle);
}

/// Último archivo soltado, tenga ruta o no (en el navegador solo hay nombre).
pub fn last_dropped(files: &[egui::DroppedFileHandle]) -> Option<egui::DroppedFileHandle> {
    files.last().cloned()
}

/// Mensaje si la ruta no es UTF-8: no se podría guardar en el preset.
const PATH_NOT_UTF8: &str = "La ruta del archivo no se puede guardar en el preset.";

/// Pide cargar `path`.
///
/// # Errors
/// Mensaje para el panel si la ruta no es UTF-8.
pub fn request_path(target: &dyn SampleRequests, path: &Path) -> Result<(), &'static str> {
    let text = path.to_str().ok_or(PATH_NOT_UTF8)?;
    target.request(SampleRef::Path(text.to_owned()));
    Ok(())
}

/// Último archivo soltado con ruta (si se sueltan varios, gana el último).
pub fn last_dropped_path(files: &[egui::DroppedFileHandle]) -> Option<PathBuf> {
    files
        .iter()
        .rev()
        .map(|f| f.path())
        .find(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
}

/// Abre el diálogo nativo (modal, en el hilo de la GUI). `None` si se cancela o si el
/// sistema no tiene diálogo (sin portal XDG): el panel sigue admitiendo arrastrar y soltar.
#[cfg(not(target_arch = "wasm32"))]
pub fn pick_wav() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Cargar sample")
        .add_filter("WAV", &["wav", "WAV"])
        .pick_file()
}

/// En el navegador no hay diálogo síncrono ni rutas de archivo: allí el panel usa
/// [`BrowserFiles`] (spec 017) y esta función nunca elige nada.
#[cfg(target_arch = "wasm32")]
pub fn pick_wav() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Recorder(RefCell<Vec<SampleRef>>);

    impl SampleRequests for Recorder {
        fn request(&self, source: SampleRef) {
            self.0.borrow_mut().push(source);
        }
    }

    #[derive(Debug)]
    struct Dropped(PathBuf);

    impl egui::DroppedFile for Dropped {
        fn path(&self) -> &Path {
            &self.0
        }

        fn bytes(&self) -> Result<Vec<u8>, String> {
            Err(String::new())
        }
    }

    fn dropped(path: Option<&str>) -> egui::DroppedFileHandle {
        std::sync::Arc::new(Dropped(path.map(PathBuf::from).unwrap_or_default()))
    }

    #[test]
    fn dropping_files_requests_exactly_the_last_path() {
        let files = [
            dropped(Some("/a/uno.wav")),
            dropped(None),
            dropped(Some("/a/dos.wav")),
        ];
        let recorder = Recorder::default();
        let path = last_dropped_path(&files).unwrap();
        request_path(&recorder, &path).unwrap();
        assert_eq!(
            *recorder.0.borrow(),
            vec![SampleRef::Path("/a/dos.wav".into())]
        );
        assert_eq!(last_dropped_path(&[dropped(None)]), None);
        assert_eq!(last_dropped_path(&[]), None);
    }

    #[test]
    fn the_last_dropped_file_wins_even_without_a_path() {
        let files = [dropped(Some("/a/uno.wav")), dropped(None)];
        let last = last_dropped(&files).unwrap();
        assert!(last.path().as_os_str().is_empty());
        assert!(last_dropped(&[]).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_paths_are_rejected_without_a_request() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        let recorder = Recorder::default();
        let path = Path::new(OsStr::from_bytes(b"/a/\xff.wav"));
        assert_eq!(request_path(&recorder, path), Err(PATH_NOT_UTF8));
        assert!(recorder.0.borrow().is_empty());
    }
}
