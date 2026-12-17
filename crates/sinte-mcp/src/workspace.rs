//! Carpeta de trabajo del servidor (spec 020, research R3): tiene la forma del directorio de
//! presets de Sinte (`drums/`, `sampler/`, `projects/`) más `wav/` para los renders y `samples/`
//! para los WAV del usuario. Todo lo que escribe el servidor cae aquí dentro, con nombres
//! validados; nada se borra y nada se sobrescribe sin `overwrite`.

use crate::error::{ToolError, ToolResult};
use sinte_preset::drums::{DRUMS_SUBDIR, DrumKit, drum_factory, drum_library};
use sinte_preset::sampler::{SAMPLER_SUBDIR, SamplerPreset, sampler_factory, sampler_library};
use sinte_preset::singer::{SINGER_SUBDIR, SingerPreset, singer_factory, singer_library};
use sinte_preset::studio::{PROJECTS_SUBDIR, Project, project_library};
use sinte_preset::{Preset, PresetError, PresetLibrary, validate_name};
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Component, Path, PathBuf};
use thiserror::Error;

/// Subcarpeta de los WAV que escribe el servidor.
pub const WAV_SUBDIR: &str = "wav";
/// Subcarpeta de las partituras de Sinte Voz (spec 022).
pub const SCORES_SUBDIR: &str = "voz/scores";
/// Subcarpeta donde el usuario deja sus WAV para el sampler.
pub const SAMPLES_SUBDIR: &str = "samples";
/// Número máximo de entradas de cada lista de [`Workspace::list_dir`].
pub const MAX_LISTED_FILES: usize = 1_000;

/// Tipo de archivo que escribe el servidor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// Preset de Sinte Osc (`<carpeta>/<nombre>.json`).
    Osc,
    /// Kit de Sinte Drums (`<carpeta>/drums/<nombre>.json`).
    Drums,
    /// Preset de Sinte Sampler (`<carpeta>/sampler/<nombre>.json`).
    Sampler,
    /// Preset de Sinte Voz (`<carpeta>/voz/<nombre>.json`, spec 022).
    Voz,
    /// Partitura de Sinte Voz (`<carpeta>/voz/scores/<nombre>.json`, spec 022).
    Score,
    /// Proyecto de Sinte Studio (`<carpeta>/projects/<nombre>.json`).
    Studio,
    /// Render (`<carpeta>/wav/<nombre>.wav`).
    Wav,
}

impl FileKind {
    /// Subcarpeta (vacía = la carpeta de trabajo).
    pub const fn subdir(self) -> &'static str {
        match self {
            Self::Osc => "",
            Self::Drums => DRUMS_SUBDIR,
            Self::Sampler => SAMPLER_SUBDIR,
            Self::Voz => SINGER_SUBDIR,
            Self::Score => SCORES_SUBDIR,
            Self::Studio => PROJECTS_SUBDIR,
            Self::Wav => WAV_SUBDIR,
        }
    }

    /// Extensión del archivo.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            _ => "json",
        }
    }

    /// Clave para los logs.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Osc => "osc",
            Self::Drums => "drums",
            Self::Sampler => "sampler",
            Self::Voz => "voz",
            Self::Score => "score",
            Self::Studio => "studio",
            Self::Wav => "wav",
        }
    }
}

/// Error al abrir la carpeta de trabajo.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WorkspaceError {
    /// La carpeta no existe o no es una carpeta.
    #[error("la carpeta de trabajo no existe o no es una carpeta")]
    NotADirectory,
    /// No hay `--dir` ni directorio de presets por defecto.
    #[error("no se encontró el directorio de presets de Sinte; indica la carpeta con --dir")]
    NoDefault,
}

/// Carpeta de trabajo (ruta canónica).
#[derive(Debug, Clone)]
pub struct Workspace {
    root: PathBuf,
}

impl Workspace {
    /// Abre una carpeta que ya existe.
    ///
    /// # Errors
    /// [`WorkspaceError::NotADirectory`] si no existe o no es una carpeta.
    pub fn open(dir: &Path) -> Result<Self, WorkspaceError> {
        let root = real_path(dir).map_err(|_| WorkspaceError::NotADirectory)?;
        if !root.is_dir() {
            return Err(WorkspaceError::NotADirectory);
        }
        Ok(Self { root })
    }

    /// Carpeta de trabajo (canónica).
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Ruta del archivo `name` de tipo `kind` (el nombre se valida).
    ///
    /// # Errors
    /// [`ToolError`] si el nombre no es válido.
    pub fn path_of(&self, kind: FileKind, name: &str) -> ToolResult<PathBuf> {
        let name = validate_name(name)?;
        Ok(self
            .root
            .join(kind.subdir())
            .join(format!("{name}.{}", kind.extension())))
    }

    /// Crea la subcarpeta de `kind` si falta y comprueba que su ruta real quede dentro de la
    /// carpeta de trabajo (un enlace simbólico no puede sacar la escritura de ella).
    fn ensure_subdir(&self, kind: FileKind) -> ToolResult<PathBuf> {
        let dir = self.root.join(kind.subdir());
        fs::create_dir_all(&dir).map_err(|e| io_error("crear la carpeta", &e))?;
        let real = real_path(&dir).map_err(|e| io_error("abrir la carpeta", &e))?;
        if !real.starts_with(&self.root) {
            return Err(ToolError::new(format!(
                "la carpeta «{}» sale de la carpeta de trabajo",
                kind.subdir()
            )));
        }
        Ok(real)
    }

    /// Escribe el archivo `name` de tipo `kind` con `write`. Sin `overwrite`, falla si ya existe
    /// (creación atómica); con `overwrite`, escribe en un temporal y lo pone en su lugar al terminar.
    /// Si `write` falla, no queda nada a medias. Devuelve la ruta escrita.
    ///
    /// # Errors
    /// Nombre inválido, archivo existente, error de E/S o el error de `write`.
    pub fn write_with(
        &self,
        kind: FileKind,
        name: &str,
        overwrite: bool,
        write: impl FnOnce(&mut BufWriter<File>) -> ToolResult<()>,
    ) -> ToolResult<PathBuf> {
        let target = self.path_of(kind, name)?;
        let dir = self.ensure_subdir(kind)?;
        let file_name = target.file_name().map(PathBuf::from).unwrap_or_default();
        let target = dir.join(&file_name);
        let staging = if overwrite {
            dir.join(format!(
                ".{}.{}.tmp",
                file_name.display(),
                std::process::id()
            ))
        } else {
            target.clone()
        };
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staging)
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::AlreadyExists if !overwrite => ToolError::new(format!(
                    "«{}» ya existe; usa otro nombre o pasa overwrite: true",
                    file_name.display()
                )),
                _ => io_error("crear el archivo", &e),
            })?;
        let mut out = BufWriter::new(file);
        let result = write(&mut out)
            .and_then(|()| out.flush().map_err(|e| io_error("escribir el archivo", &e)));
        drop(out);
        let result = result.and_then(|()| {
            if overwrite {
                fs::rename(&staging, &target).map_err(|e| io_error("reemplazar el archivo", &e))
            } else {
                Ok(())
            }
        });
        if let Err(error) = result {
            // Solo se quita lo que esta llamada acaba de crear.
            let _ = fs::remove_file(&staging);
            return Err(error);
        }
        tracing::info!(event = "mcp_file_written", kind = kind.key(), name = %file_name.display());
        tracing::debug!(event = "mcp_file_written", path = %target.display());
        Ok(target)
    }

    /// Escribe un texto (JSON de un preset o proyecto).
    ///
    /// # Errors
    /// Como [`Workspace::write_with`].
    pub fn write_text(
        &self,
        kind: FileKind,
        name: &str,
        text: &str,
        overwrite: bool,
    ) -> ToolResult<PathBuf> {
        self.write_with(kind, name, overwrite, |out| {
            out.write_all(text.as_bytes())
                .map_err(|e| io_error("escribir el archivo", &e))
        })
    }

    /// Ruta real de un WAV del usuario dada relativa a la carpeta de trabajo: sin `..` ni ruta
    /// absoluta, y su ruta real (siguiendo enlaces) dentro de la carpeta.
    ///
    /// # Errors
    /// [`ToolError`] si la ruta no es válida, sale de la carpeta, no existe o no es un `.wav`.
    pub fn sample_path(&self, relative: &str) -> ToolResult<String> {
        let path = Path::new(relative);
        let plain = !relative.trim().is_empty()
            && path
                .components()
                .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
        if !plain {
            return Err(ToolError::new(
                "«file» debe ser una ruta relativa a la carpeta de trabajo, sin «..»",
            ));
        }
        let real = real_path(&self.root.join(path))
            .map_err(|_| ToolError::new(format!("no existe el archivo «{relative}»")))?;
        if !real.starts_with(&self.root) {
            return Err(ToolError::new(format!(
                "«{relative}» sale de la carpeta de trabajo"
            )));
        }
        let is_wav = real
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("wav"));
        if !real.is_file() || !is_wav {
            return Err(ToolError::new(format!(
                "«{relative}» no es un archivo .wav"
            )));
        }
        real.to_str()
            .map(str::to_owned)
            .ok_or_else(|| ToolError::new("la ruta del sample debe ser UTF-8"))
    }

    /// Nombres (sin extensión) de los archivos `.<extension>` de una subcarpeta, ordenados.
    pub fn list_dir(&self, subdir: &str, extension: &str) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.root.join(subdir)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| {
                p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(extension))
            })
            .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
            .filter(|name| !name.starts_with('.'))
            .take(MAX_LISTED_FILES)
            .collect();
        names.sort();
        names
    }

    /// Preset de Sinte Osc: de la carpeta o, si no está ahí, de fábrica.
    ///
    /// # Errors
    /// Si no existe o no se puede leer.
    pub fn osc_preset(&self, name: &str) -> ToolResult<Preset> {
        let library = PresetLibrary::new(&self.root);
        resolve(
            name,
            library.exists(name),
            || library.load(name),
            || sinte_preset::factory(name),
        )
    }

    /// Kit de Sinte Drums: de la carpeta o de fábrica.
    ///
    /// # Errors
    /// Si no existe o no se puede leer.
    pub fn drum_kit(&self, name: &str) -> ToolResult<DrumKit> {
        let library = drum_library(&self.root);
        resolve(
            name,
            library.exists(name),
            || library.load(name),
            || drum_factory(name),
        )
    }

    /// Preset de Sinte Sampler: de la carpeta o de fábrica.
    ///
    /// # Errors
    /// Si no existe o no se puede leer.
    pub fn sampler_preset(&self, name: &str) -> ToolResult<SamplerPreset> {
        let library = sampler_library(&self.root);
        resolve(
            name,
            library.exists(name),
            || library.load(name),
            || sampler_factory(name),
        )
    }

    /// Preset de Sinte Voz: de la carpeta o de fábrica.
    ///
    /// # Errors
    /// Si no existe o no se puede leer.
    pub fn singer_preset(&self, name: &str) -> ToolResult<SingerPreset> {
        let library = singer_library(&self.root);
        resolve(
            name,
            library.exists(name),
            || library.load(name),
            || singer_factory(name),
        )
    }

    /// Partitura de Sinte Voz de la carpeta.
    ///
    /// # Errors
    /// Si no existe, no se puede leer o no es válida.
    pub fn score(&self, name: &str) -> ToolResult<sinte_preset::singer::Score> {
        let name = validate_name(name)?;
        let path = self.path_of(FileKind::Score, &name)?;
        let text = fs::read_to_string(&path)
            .map_err(|_| ToolError::new(format!("no existe la partitura «{name}»")))?;
        sinte_preset::singer::Score::from_json(&text)
            .map(|d| d.score)
            .map_err(|e| ToolError::new(format!("partitura «{name}»: {e}")))
    }

    /// Proyecto de Sinte Studio de la carpeta.
    ///
    /// # Errors
    /// Si no existe o no es válido.
    pub fn project(&self, name: &str) -> ToolResult<Project> {
        let name = validate_name(name)?;
        project_library(&self.root)
            .load(&name)
            .map_err(|e| ToolError::new(format!("proyecto «{name}»: {e}")))
    }
}

/// Ruta real (siguiendo enlaces) sin el prefijo `\\?\` que Windows agrega al canonicalizar:
/// así la ruta que ven el usuario y los programas (y la que se guarda en un preset del sampler)
/// es la de siempre.
fn real_path(path: &Path) -> std::io::Result<PathBuf> {
    fs::canonicalize(path).map(without_verbatim_prefix)
}

/// Quita `\\?\` de `\\?\C:\…` y pasa `\\?\UNC\servidor\…` a `\\servidor\…`; deja igual
/// cualquier otra ruta.
fn without_verbatim_prefix(path: PathBuf) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path;
    };
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path,
    }
}

/// Busca primero en la carpeta y después en fábrica.
fn resolve<P>(
    name: &str,
    in_workspace: bool,
    load: impl FnOnce() -> Result<sinte_preset::DecodedOf<P>, PresetError>,
    factory: impl FnOnce() -> Option<P>,
) -> ToolResult<P> {
    if in_workspace {
        return load()
            .map(|d| d.preset)
            .map_err(|e| ToolError::new(format!("«{name}»: {e}")));
    }
    factory().ok_or_else(|| {
        ToolError::new(format!(
            "no existe «{name}» ni en la carpeta de trabajo ni entre los de fábrica (usa list_files)"
        ))
    })
}

fn io_error(what: &str, error: &std::io::Error) -> ToolError {
    ToolError::new(format!("no se pudo {what}: {}", error.kind()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbatim_prefix_is_removed() {
        let simple = |p: &str| without_verbatim_prefix(PathBuf::from(p));
        assert_eq!(simple(r"\\?\C:\Users\x"), PathBuf::from(r"C:\Users\x"));
        assert_eq!(simple(r"\\?\UNC\srv\share"), PathBuf::from(r"\\srv\share"));
        assert_eq!(simple("/home/x"), PathBuf::from("/home/x"));
        assert_eq!(
            simple(r"\\?\GLOBALROOT\x"),
            PathBuf::from(r"\\?\GLOBALROOT\x")
        );
    }

    fn workspace() -> (tempfile::TempDir, Workspace) {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::open(dir.path()).unwrap();
        (dir, ws)
    }

    #[test]
    fn open_requires_an_existing_directory() {
        let (dir, _) = workspace();
        assert_eq!(
            Workspace::open(&dir.path().join("no")).err(),
            Some(WorkspaceError::NotADirectory)
        );
        let file = dir.path().join("f");
        fs::write(&file, "x").unwrap();
        assert_eq!(
            Workspace::open(&file).err(),
            Some(WorkspaceError::NotADirectory)
        );
    }

    #[test]
    fn paths_follow_the_preset_directory_layout() {
        let (_dir, ws) = workspace();
        let root = ws.root().to_owned();
        let cases = [
            (FileKind::Osc, root.join("Bajo.json")),
            (FileKind::Drums, root.join("drums").join("Bajo.json")),
            (FileKind::Sampler, root.join("sampler").join("Bajo.json")),
            (FileKind::Studio, root.join("projects").join("Bajo.json")),
            (FileKind::Wav, root.join("wav").join("Bajo.wav")),
        ];
        for (kind, expected) in cases {
            assert_eq!(ws.path_of(kind, " Bajo ").ok(), Some(expected));
        }
    }

    #[test]
    fn names_cannot_escape_the_workspace() {
        let (_dir, ws) = workspace();
        for bad in [
            "../fuera",
            "a/b",
            "a\\b",
            "",
            ".oculto",
            "CON",
            "/etc/passwd",
        ] {
            assert!(ws.path_of(FileKind::Wav, bad).is_err(), "{bad}");
            assert!(
                ws.write_text(FileKind::Osc, bad, "{}", true).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn writes_never_overwrite_unless_asked() {
        let (_dir, ws) = workspace();
        let path = ws.write_text(FileKind::Drums, "Kit", "uno", false).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "uno");
        let error = ws
            .write_text(FileKind::Drums, "Kit", "dos", false)
            .unwrap_err();
        assert!(error.0.contains("ya existe"), "{error}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "uno");
        ws.write_text(FileKind::Drums, "Kit", "tres", true).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "tres");
        assert_eq!(ws.list_dir("drums", "json"), vec!["Kit".to_owned()]);
    }

    #[test]
    fn a_failed_write_leaves_nothing_behind() {
        let (_dir, ws) = workspace();
        let fail = |_: &mut BufWriter<File>| Err(ToolError::new("falló"));
        assert!(ws.write_with(FileKind::Wav, "Nuevo", false, fail).is_err());
        assert!(!ws.root().join("wav").join("Nuevo.wav").exists());
        ws.write_text(FileKind::Wav, "Viejo", "audio", false)
            .unwrap();
        assert!(ws.write_with(FileKind::Wav, "Viejo", true, fail).is_err());
        let path = ws.root().join("wav").join("Viejo.wav");
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            "audio",
            "el viejo sigue intacto"
        );
        assert_eq!(fs::read_dir(ws.root().join("wav")).unwrap().count(), 1);
    }

    #[test]
    fn sample_paths_stay_inside() {
        let (dir, ws) = workspace();
        fs::create_dir(dir.path().join("samples")).unwrap();
        fs::write(dir.path().join("samples").join("voz.wav"), "x").unwrap();
        fs::write(dir.path().join("notas.txt"), "x").unwrap();
        let ok = ws.sample_path("samples/voz.wav").unwrap();
        assert!(Path::new(&ok).is_absolute() && ok.ends_with("voz.wav"));
        assert!(ws.sample_path("./samples/voz.wav").is_ok());
        for bad in [
            "",
            "../x.wav",
            "samples/../../x.wav",
            "/etc/x.wav",
            "notas.txt",
            "nada.wav",
        ] {
            assert!(ws.sample_path(bad).is_err(), "{bad}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_cannot_leave_the_workspace() {
        let (dir, ws) = workspace();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("fuera.wav"), "x").unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("wav")).unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("enlace")).unwrap();
        assert!(ws.write_text(FileKind::Wav, "X", "x", false).is_err());
        assert!(!outside.path().join("X.wav").exists());
        assert!(ws.sample_path("enlace/fuera.wav").is_err());
    }

    #[test]
    fn sounds_resolve_from_the_workspace_then_the_factory() {
        let (_dir, ws) = workspace();
        assert_eq!(
            ws.osc_preset("Acid Line").map(|p| p.name).ok(),
            Some("Acid Line".into())
        );
        assert!(ws.drum_kit("House").is_ok());
        assert!(ws.sampler_preset("Pluck").is_ok());
        assert!(ws.osc_preset("No existe").is_err());
        let mut mine = Preset::defaults("Acid Line");
        mine.set(sinte_core::ParamId::Cutoff, 321.0);
        ws.write_text(
            FileKind::Osc,
            "Acid Line",
            &sinte_preset::to_json(&mine),
            false,
        )
        .unwrap();
        let loaded = ws.osc_preset("Acid Line").unwrap();
        assert!((loaded.get(sinte_core::ParamId::Cutoff) - 321.0).abs() < 1e-3);
        assert!(ws.project("Nada").is_err());
    }
}
