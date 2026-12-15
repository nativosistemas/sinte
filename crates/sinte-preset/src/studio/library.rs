//! Biblioteca de proyectos en `<dir de presets>/projects` (FR-1061): mismos nombres válidos y
//! guardado atómico que los presets, con el límite de 4 MiB al leer. Solo para hilos no-RT.
//! En el navegador vive en un almacén clave → texto (spec 018), como los presets (spec 015).

use super::format::{MAX_PROJECT_BYTES, Project, ProjectError};
use crate::PresetError;
use crate::library::{MAX_LISTED_PRESETS, create_temp, validate_name};
use crate::text_store::TextStore;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Subcarpeta de los proyectos dentro del directorio de presets.
pub const PROJECTS_SUBDIR: &str = "projects";
const EXTENSION: &str = "json";

/// Dónde viven los proyectos.
#[derive(Clone)]
enum Location {
    Dir(PathBuf),
    Store {
        store: Arc<dyn TextStore>,
        prefix: String,
    },
}

/// Proyectos guardados en un directorio o en un almacén clave → texto.
#[derive(Clone)]
pub struct ProjectLibrary {
    location: Location,
}

impl std::fmt::Debug for ProjectLibrary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.location {
            Location::Dir(dir) => f.debug_struct("ProjectLibrary").field("dir", dir).finish(),
            Location::Store { prefix, .. } => f
                .debug_struct("ProjectLibrary")
                .field("prefix", prefix)
                .finish_non_exhaustive(),
        }
    }
}

impl PartialEq for ProjectLibrary {
    fn eq(&self, other: &Self) -> bool {
        match (&self.location, &other.location) {
            (Location::Dir(a), Location::Dir(b)) => a == b,
            (
                Location::Store {
                    store: a,
                    prefix: pa,
                },
                Location::Store {
                    store: b,
                    prefix: pb,
                },
            ) => Arc::ptr_eq(a, b) && pa == pb,
            _ => false,
        }
    }
}

impl Eq for ProjectLibrary {}

/// Biblioteca de proyectos dentro del directorio de presets `presets_dir`.
pub fn project_library(presets_dir: &Path) -> ProjectLibrary {
    ProjectLibrary::new(presets_dir.join(PROJECTS_SUBDIR))
}

fn io(error: &std::io::Error) -> ProjectError {
    ProjectError::Library(PresetError::Io(error.kind().to_string()))
}

impl ProjectLibrary {
    /// Biblioteca en `dir` (no se crea hasta el primer guardado).
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            location: Location::Dir(dir.into()),
        }
    }

    /// Biblioteca en `store`, con claves `<prefix><nombre>` (spec 018: `localStorage`).
    pub fn in_store(store: Arc<dyn TextStore>, prefix: impl Into<String>) -> Self {
        Self {
            location: Location::Store {
                store,
                prefix: prefix.into(),
            },
        }
    }

    /// Directorio, si vive en uno.
    pub fn dir(&self) -> Option<&Path> {
        match &self.location {
            Location::Dir(dir) => Some(dir),
            Location::Store { .. } => None,
        }
    }

    fn file_for(dir: &Path, valid: &str, extension: &str) -> PathBuf {
        dir.join(format!("{valid}.{extension}"))
    }

    /// Ruta del WAV exportado del proyecto `name` (junto al proyecto).
    ///
    /// # Errors
    /// Nombre no válido, o [`PresetError::NotFound`] si la biblioteca no vive en un directorio.
    pub fn wav_path_for(&self, name: &str) -> Result<PathBuf, ProjectError> {
        let valid = validate_name(name)?;
        let dir = self
            .dir()
            .ok_or(ProjectError::Library(PresetError::NotFound))?;
        Ok(Self::file_for(dir, &valid, "wav"))
    }

    /// Nombres de los proyectos guardados, ordenados sin distinguir mayúsculas.
    ///
    /// # Errors
    /// Error de E/S si el directorio existe pero no se puede leer (o el almacén falla).
    pub fn list(&self) -> Result<Vec<String>, ProjectError> {
        let stems: Vec<String> = match &self.location {
            Location::Dir(dir) => dir_stems(dir)?,
            Location::Store { store, prefix } => store
                .keys()?
                .into_iter()
                .filter_map(|key| key.strip_prefix(prefix.as_str()).map(str::to_owned))
                .collect(),
        };
        let mut names: Vec<String> = stems
            .into_iter()
            .filter(|stem| validate_name(stem).is_ok_and(|valid| valid == *stem))
            .take(MAX_LISTED_PRESETS)
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        Ok(names)
    }

    /// Carga un proyecto por nombre; el nombre del archivo (o de la clave) manda.
    ///
    /// # Errors
    /// Nombre no válido, inexistente, demasiado grande o inválido.
    pub fn load(&self, name: &str) -> Result<Project, ProjectError> {
        let valid = validate_name(name)?;
        let mut project = match &self.location {
            Location::Dir(dir) => load_path(&Self::file_for(dir, &valid, EXTENSION))?,
            Location::Store { store, prefix } => {
                let text = store
                    .get(&format!("{prefix}{valid}"))?
                    .ok_or(ProjectError::Library(PresetError::NotFound))?;
                if u64::try_from(text.len()).unwrap_or(u64::MAX) > MAX_PROJECT_BYTES {
                    return Err(ProjectError::TooLarge);
                }
                Project::from_json(&text)?
            }
        };
        project.name = valid;
        Ok(project)
    }

    /// Guarda (sobrescribe); en disco, de forma atómica. Devuelve la ruta, si hay archivo.
    ///
    /// # Errors
    /// Nombre no válido, proyecto demasiado grande para el almacén o error de E/S.
    pub fn save(&self, project: &Project) -> Result<Option<PathBuf>, ProjectError> {
        let valid = validate_name(&project.name)?;
        let mut named = project.clone();
        named.name.clone_from(&valid);
        let json = named.to_json();
        match &self.location {
            Location::Dir(dir) => save_file(dir, &valid, &json).map(Some),
            Location::Store { store, prefix } => {
                // Lo que no se podría volver a cargar no se guarda.
                if u64::try_from(json.len()).unwrap_or(u64::MAX) > MAX_PROJECT_BYTES {
                    return Err(ProjectError::TooLarge);
                }
                store.set(&format!("{prefix}{valid}"), &json)?;
                Ok(None)
            }
        }
    }
}

fn dir_stems(dir: &Path) -> Result<Vec<String>, ProjectError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io(&e)),
    };
    Ok(entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()? != EXTENSION {
                return None;
            }
            path.file_stem()?.to_str().map(str::to_owned)
        })
        .collect())
}

fn save_file(dir: &Path, valid: &str, json: &str) -> Result<PathBuf, ProjectError> {
    fs::create_dir_all(dir).map_err(|e| io(&e))?;
    let path = ProjectLibrary::file_for(dir, valid, EXTENSION);
    let temp = dir.join(format!(".{valid}.{EXTENSION}.tmp"));
    let write = || -> std::io::Result<()> {
        let mut file = create_temp(&temp)?;
        file.write_all(json.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temp, &path)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&temp);
        io(&e)
    })?;
    Ok(path)
}

/// Carga un proyecto desde una ruta, con el límite de tamaño. Sin nombre en el JSON, toma el del
/// archivo.
///
/// # Errors
/// Archivo inexistente, demasiado grande, ilegible o inválido.
pub fn load_path(path: &Path) -> Result<Project, ProjectError> {
    let file = fs::File::open(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => ProjectError::Library(PresetError::NotFound),
        // En Windows abrir un directorio falla con «acceso denegado»: igual que en Unix.
        _ if path.is_dir() => ProjectError::Library(PresetError::NotFound),
        _ => io(&e),
    })?;
    let metadata = file.metadata().map_err(|e| io(&e))?;
    if !metadata.is_file() {
        return Err(ProjectError::Library(PresetError::NotFound));
    }
    if metadata.len() > MAX_PROJECT_BYTES {
        return Err(ProjectError::TooLarge);
    }
    let mut text = String::new();
    file.take(MAX_PROJECT_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| io(&e))?;
    let mut project = Project::from_json(&text)?;
    if project.name.is_empty() {
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .clone_into(&mut project.name);
    }
    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sinte_core::studio::TrackKind;

    #[test]
    fn save_list_load_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let library = project_library(dir.path());
        assert_eq!(library.list().unwrap(), Vec::<String>::new());
        let mut project = Project::empty("  Mi canción  ");
        project
            .tracks
            .push(super::super::TrackState::new(TrackKind::Drums));
        let path = library.save(&project).unwrap().unwrap();
        assert!(path.ends_with("projects/Mi canción.json"));
        assert_eq!(library.list().unwrap(), vec!["Mi canción".to_owned()]);
        let back = library.load("Mi canción").unwrap();
        assert_eq!(back.name, "Mi canción");
        assert_eq!(back.tracks, project.tracks);
        assert!(
            library
                .wav_path_for("Mi canción")
                .unwrap()
                .ends_with("Mi canción.wav")
        );
    }

    #[test]
    fn bad_names_and_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        let library = project_library(dir.path());
        assert!(library.save(&Project::empty("../fuera")).is_err());
        assert_eq!(
            library.load("nada"),
            Err(ProjectError::Library(PresetError::NotFound))
        );
        let dir = library.dir().unwrap();
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("roto.json"), "{").unwrap();
        assert!(matches!(library.load("roto"), Err(ProjectError::Json(..))));
    }

    #[test]
    fn projects_live_in_a_text_store_too() {
        use crate::text_store::MemoryTextStore;
        let store = Arc::new(MemoryTextStore::default());
        let library = ProjectLibrary::in_store(store.clone(), "sinte-studio/projects/");
        assert_eq!(library.dir(), None);
        assert!(
            library.wav_path_for("x").is_err(),
            "sin directorio no hay WAV junto al proyecto"
        );
        let mut project = Project::empty("Tema");
        project
            .tracks
            .push(super::super::TrackState::new(TrackKind::Sinte));
        assert_eq!(library.save(&project).unwrap(), None);
        store.set("otra-cosa/Tema", "{}").unwrap();
        store.set("sinte-studio/projects/../x", "{}").unwrap();
        assert_eq!(library.list().unwrap(), vec!["Tema".to_owned()]);
        let back = library.load("Tema").unwrap();
        assert_eq!(back.tracks, project.tracks);
        assert_eq!(
            library.load("nada"),
            Err(ProjectError::Library(PresetError::NotFound))
        );
        store.set("sinte-studio/projects/roto", "{").unwrap();
        assert!(matches!(library.load("roto"), Err(ProjectError::Json(..))));
        let huge = "x".repeat(usize::try_from(MAX_PROJECT_BYTES).unwrap() + 1);
        store.set("sinte-studio/projects/enorme", &huge).unwrap();
        assert_eq!(library.load("enorme"), Err(ProjectError::TooLarge));
    }
}
