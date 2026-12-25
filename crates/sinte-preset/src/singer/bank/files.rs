//! De dónde salen los archivos de un banco: una carpeta del disco o un `.zip` en memoria. Las
//! rutas son relativas, con `/`, y nunca salen de la carpeta (contracts/oto-format.md).

use super::oto::safe_name;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Por qué no se pudo leer un archivo del banco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileIssue {
    /// No existe.
    NotFound,
    /// Más grande que el límite.
    TooLarge,
    /// Fuera de la carpeta (ruta rara o enlace).
    Outside,
    /// Error de lectura.
    Io,
}

/// Archivos de un banco.
pub trait BankFiles {
    /// Nombre de la carpeta (o del `.zip`).
    fn folder_name(&self) -> String;
    /// `oto.ini` de la raíz y de las subcarpetas (hasta dos niveles), en orden.
    fn oto_files(&self) -> Vec<String>;
    /// Bytes de un archivo de como mucho `max` bytes.
    ///
    /// # Errors
    /// [`FileIssue`].
    fn read(&self, rel: &str, max: u64) -> Result<Vec<u8>, FileIssue>;
}

/// Banco en una carpeta del disco.
#[derive(Debug, Clone)]
pub struct DirFiles {
    root: PathBuf,
}

impl DirFiles {
    /// Abre una carpeta. `None` si no existe o no es una carpeta.
    pub fn open(dir: &Path) -> Option<Self> {
        let root = fs::canonicalize(dir).ok()?;
        root.is_dir().then_some(Self { root })
    }

    fn walk(&self, rel: &str, depth: usize, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(self.root.join(rel)) else {
            return;
        };
        let mut names: Vec<(String, bool)> = entries
            .filter_map(Result::ok)
            .filter_map(|e| {
                let meta = fs::symlink_metadata(e.path()).ok()?;
                if meta.file_type().is_symlink() {
                    return None;
                }
                Some((e.file_name().to_string_lossy().into_owned(), meta.is_dir()))
            })
            .collect();
        names.sort();
        for (name, is_dir) in names {
            let path = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            if is_dir && depth < 2 {
                self.walk(&path, depth + 1, out);
            } else if !is_dir && name.eq_ignore_ascii_case("oto.ini") {
                out.push(path);
            }
        }
    }
}

impl BankFiles for DirFiles {
    fn folder_name(&self) -> String {
        self.root
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    }

    fn oto_files(&self) -> Vec<String> {
        let mut out = Vec::new();
        // La raíz primero, después las subcarpetas.
        self.walk("", 0, &mut out);
        out.sort_by_key(|p| (p.matches('/').count(), p.clone()));
        out
    }

    fn read(&self, rel: &str, max: u64) -> Result<Vec<u8>, FileIssue> {
        if !safe_name(rel) {
            return Err(FileIssue::Outside);
        }
        let path = self.root.join(rel);
        let meta = fs::symlink_metadata(&path).map_err(|_| FileIssue::NotFound)?;
        if meta.file_type().is_symlink() {
            return Err(FileIssue::Outside);
        }
        if !meta.is_file() {
            return Err(FileIssue::NotFound);
        }
        if meta.len() > max {
            return Err(FileIssue::TooLarge);
        }
        let resolved = fs::canonicalize(&path).map_err(|_| FileIssue::Io)?;
        if !resolved.starts_with(&self.root) {
            return Err(FileIssue::Outside);
        }
        fs::read(resolved).map_err(|_| FileIssue::Io)
    }
}

/// Banco en memoria (un `.zip` ya leído, o pruebas). Las claves son rutas relativas con `/`.
#[derive(Debug, Clone, Default)]
pub struct MemFiles {
    /// Nombre.
    pub name: String,
    /// Archivos.
    pub files: BTreeMap<String, Vec<u8>>,
}

impl BankFiles for MemFiles {
    fn folder_name(&self) -> String {
        self.name.clone()
    }

    fn oto_files(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .files
            .keys()
            .filter(|k| {
                k.rsplit('/')
                    .next()
                    .is_some_and(|n| n.eq_ignore_ascii_case("oto.ini"))
                    && k.matches('/').count() <= 2
            })
            .cloned()
            .collect();
        out.sort_by_key(|p| (p.matches('/').count(), p.clone()));
        out
    }

    fn read(&self, rel: &str, max: u64) -> Result<Vec<u8>, FileIssue> {
        if !safe_name(rel) {
            return Err(FileIssue::Outside);
        }
        let bytes = self.files.get(rel).ok_or(FileIssue::NotFound)?;
        if bytes.len() as u64 > max {
            return Err(FileIssue::TooLarge);
        }
        Ok(bytes.clone())
    }
}
