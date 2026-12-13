//! Biblioteca de proyectos en `<dir de presets>/projects` (FR-1061): mismos nombres válidos y
//! guardado atómico que los presets, con el límite de 4 MiB al leer. Solo para hilos no-RT.

use super::format::{MAX_PROJECT_BYTES, Project, ProjectError};
use crate::PresetError;
use crate::library::{MAX_LISTED_PRESETS, create_temp, validate_name};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Subcarpeta de los proyectos dentro del directorio de presets.
pub const PROJECTS_SUBDIR: &str = "projects";
const EXTENSION: &str = "json";

/// Proyectos guardados en un directorio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectLibrary {
    dir: PathBuf,
}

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
        Self { dir: dir.into() }
    }

    /// Directorio.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Ruta del proyecto `name` (nombre validado).
    ///
    /// # Errors
    /// Nombre no válido.
    pub fn path_for(&self, name: &str) -> Result<PathBuf, ProjectError> {
        let valid = validate_name(name)?;
        Ok(self.dir.join(format!("{valid}.{EXTENSION}")))
    }

    /// Ruta del WAV exportado del proyecto `name`.
    ///
    /// # Errors
    /// Nombre no válido.
    pub fn wav_path_for(&self, name: &str) -> Result<PathBuf, ProjectError> {
        let valid = validate_name(name)?;
        Ok(self.dir.join(format!("{valid}.wav")))
    }

    /// Nombres de los proyectos guardados, ordenados sin distinguir mayúsculas.
    ///
    /// # Errors
    /// Error de E/S si el directorio existe pero no se puede leer.
    pub fn list(&self) -> Result<Vec<String>, ProjectError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io(&e)),
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_ok_and(|t| t.is_file()))
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension()? != EXTENSION {
                    return None;
                }
                let stem = path.file_stem()?.to_str()?;
                validate_name(stem).ok().filter(|valid| valid == stem)
            })
            .take(MAX_LISTED_PRESETS)
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        Ok(names)
    }

    /// Carga un proyecto por nombre; el nombre del archivo manda.
    ///
    /// # Errors
    /// Nombre no válido, inexistente, demasiado grande o inválido.
    pub fn load(&self, name: &str) -> Result<Project, ProjectError> {
        let mut project = load_path(&self.path_for(name)?)?;
        project.name = validate_name(name)?;
        Ok(project)
    }

    /// Guarda (sobrescribe) de forma atómica y devuelve la ruta.
    ///
    /// # Errors
    /// Nombre no válido o error de E/S.
    pub fn save(&self, project: &Project) -> Result<PathBuf, ProjectError> {
        let valid = validate_name(&project.name)?;
        fs::create_dir_all(&self.dir).map_err(|e| io(&e))?;
        let path = self.path_for(&valid)?;
        let temp = self.dir.join(format!(".{valid}.{EXTENSION}.tmp"));
        let mut named = project.clone();
        named.name.clone_from(&valid);
        let write = || -> std::io::Result<()> {
            let mut file = create_temp(&temp)?;
            file.write_all(named.to_json().as_bytes())?;
            file.sync_all()?;
            fs::rename(&temp, &path)
        };
        write().map_err(|e| {
            let _ = fs::remove_file(&temp);
            io(&e)
        })?;
        Ok(path)
    }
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
        let path = library.save(&project).unwrap();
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
        fs::create_dir_all(library.dir()).unwrap();
        fs::write(library.dir().join("roto.json"), "{").unwrap();
        assert!(matches!(library.load("roto"), Err(ProjectError::Json(..))));
    }
}
