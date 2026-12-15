//! Proyectos de Sinte Studio (spec 010): formato `sinte-studio-project` v1, captura y aplicación
//! sobre el estado del estudio, biblioteca de proyectos (en disco o en un almacén) y render
//! offline. Nunca desde el hilo de audio.

pub mod format;
pub mod library;
pub mod render;

pub use format::{
    MAX_PROJECT_BYTES, PROJECT_FORMAT_ID, PROJECT_FORMAT_VERSION, Project, ProjectError, Sound,
    TrackState,
};
pub use library::{PROJECTS_SUBDIR, ProjectLibrary, project_library};
