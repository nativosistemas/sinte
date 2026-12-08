//! Biblioteca de presets de usuario en disco (FR-403 – FR-405). Solo para hilos no-RT.

use crate::PresetError;
use crate::format::{DecodedOf, MAX_PRESET_BYTES, PresetFormat, SinteFormat};
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

/// Longitud máxima de un nombre de preset, en caracteres.
pub const MAX_NAME_CHARS: usize = 48;
/// Número máximo de presets que se listan.
pub const MAX_LISTED_PRESETS: usize = 1_000;
/// Variable de entorno que fija el directorio de presets.
pub const PRESET_DIR_ENV: &str = "SINTE_PRESET_DIR";
/// Extensión de los archivos de preset.
const EXTENSION: &str = "json";
/// Signos permitidos en un nombre además de letras y dígitos.
const NAME_PUNCTUATION: &str = " -_().";
/// Dispositivos reservados en Windows sin número (no pueden ser nombres de archivo).
const RESERVED_DEVICES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
/// Dispositivos reservados en Windows seguidos de un «dígito» de [`RESERVED_PORT_DIGITS`].
const RESERVED_PORTS: [&str; 2] = ["COM", "LPT"];
/// «Dígitos» de puerto reservados: Windows también reserva los superíndices ¹ ² ³.
const RESERVED_PORT_DIGITS: &str = "0123456789¹²³";

/// `true` si `stem` (nombre sin extensión) es un dispositivo reservado de Windows:
/// `CON`, `PRN`, `AUX`, `NUL`, `COM0`–`COM9`, `LPT0`–`LPT9` y sus variantes `¹ ² ³`.
fn is_reserved_device(stem: &str) -> bool {
    if RESERVED_DEVICES
        .iter()
        .any(|device| device.eq_ignore_ascii_case(stem))
    {
        return true;
    }
    let mut chars = stem.chars();
    let Some(digit) = chars.next_back() else {
        return false;
    };
    RESERVED_PORT_DIGITS.contains(digit)
        && RESERVED_PORTS
            .iter()
            .any(|port| port.eq_ignore_ascii_case(chars.as_str()))
}

/// Valida un nombre de preset y lo devuelve sin espacios en los extremos (FR-404).
///
/// # Errors
/// [`PresetError::InvalidName`] con el motivo.
pub fn validate_name(name: &str) -> Result<String, PresetError> {
    let name = name.trim();
    let chars = name.chars().count();
    if chars == 0 {
        return Err(PresetError::InvalidName("el nombre está vacío"));
    }
    if chars > MAX_NAME_CHARS {
        return Err(PresetError::InvalidName("máximo 48 caracteres"));
    }
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || NAME_PUNCTUATION.contains(c))
    {
        return Err(PresetError::InvalidName(
            "solo letras, dígitos, espacios y - _ ( ) .",
        ));
    }
    if name.starts_with('.') || name.ends_with('.') {
        return Err(PresetError::InvalidName(
            "no puede empezar ni terminar por punto",
        ));
    }
    let stem = name.split('.').next().unwrap_or(name);
    if is_reserved_device(stem.trim()) {
        return Err(PresetError::InvalidName("nombre reservado del sistema"));
    }
    Ok(name.to_owned())
}

/// Directorio de presets según el entorno: `SINTE_PRESET_DIR` o el directorio de
/// configuración de la plataforma + `sinte/presets`.
pub fn default_dir() -> Option<PathBuf> {
    dir_from_env(|key| std::env::var_os(key))
}

/// Lógica de [`default_dir`] con el entorno inyectado (testeable).
fn dir_from_env(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let non_empty = |key: &str| env(key).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(dir) = non_empty(PRESET_DIR_ENV) {
        return Some(dir);
    }
    let base = if cfg!(windows) {
        non_empty("APPDATA")
    } else if cfg!(target_os = "macos") {
        non_empty("HOME").map(|home| home.join("Library").join("Application Support"))
    } else {
        non_empty("XDG_CONFIG_HOME").or_else(|| non_empty("HOME").map(|home| home.join(".config")))
    };
    base.map(|base| base.join("sinte").join("presets"))
}

/// Presets de usuario guardados en un directorio.
pub struct PresetLibraryOf<F: PresetFormat> {
    dir: PathBuf,
    _format: PhantomData<fn() -> F>,
}

/// Biblioteca de presets de Sinte.
pub type PresetLibrary = PresetLibraryOf<SinteFormat>;

impl<F: PresetFormat> std::fmt::Debug for PresetLibraryOf<F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PresetLibrary")
            .field("dir", &self.dir)
            .finish()
    }
}

impl<F: PresetFormat> PartialEq for PresetLibraryOf<F> {
    fn eq(&self, other: &Self) -> bool {
        self.dir == other.dir
    }
}

impl<F: PresetFormat> Eq for PresetLibraryOf<F> {}

impl<F: PresetFormat> Clone for PresetLibraryOf<F> {
    fn clone(&self) -> Self {
        Self::new(self.dir.clone())
    }
}

impl<F: PresetFormat> PresetLibraryOf<F> {
    /// Biblioteca en `dir` (no se crea hasta el primer guardado).
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            _format: PhantomData,
        }
    }

    /// Directorio de la biblioteca.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path_for(&self, valid_name: &str) -> PathBuf {
        self.dir.join(format!("{valid_name}.{EXTENSION}"))
    }

    /// Nombres de los presets guardados, ordenados sin distinguir mayúsculas. Un directorio
    /// inexistente es una biblioteca vacía; los archivos con nombres no válidos se ignoran.
    ///
    /// # Errors
    /// [`PresetError::Io`] si el directorio existe pero no se puede leer.
    pub fn list(&self) -> Result<Vec<String>, PresetError> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(PresetError::io(&e)),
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

    /// `true` si existe un preset con ese nombre.
    pub fn exists(&self, name: &str) -> bool {
        validate_name(name).is_ok_and(|valid| self.path_for(&valid).is_file())
    }

    /// Carga un preset por nombre. El nombre del archivo manda sobre el del JSON.
    ///
    /// # Errors
    /// Nombre no válido, preset inexistente, archivo demasiado grande o formato incorrecto.
    pub fn load(&self, name: &str) -> Result<DecodedOf<F::Preset>, PresetError> {
        let valid = validate_name(name)?;
        let mut decoded = load_path_as::<F>(&self.path_for(&valid))?;
        F::set_name(&mut decoded.preset, valid);
        Ok(decoded)
    }

    /// Guarda el preset (sobrescribe si existe) de forma atómica: archivo temporal + rename.
    ///
    /// El temporal se crea con `create_new`: nunca se escribe a través de un enlace simbólico
    /// o un archivo que ya estuviera en esa ruta.
    ///
    /// # Errors
    /// Nombre no válido o error de E/S.
    pub fn save(&self, preset: &F::Preset) -> Result<PathBuf, PresetError> {
        let valid = validate_name(F::name(preset))?;
        fs::create_dir_all(&self.dir).map_err(|e| PresetError::io(&e))?;
        let path = self.path_for(&valid);
        let temp = self.dir.join(format!(".{valid}.{EXTENSION}.tmp"));
        let mut named = preset.clone();
        F::set_name(&mut named, valid);
        let write = || -> std::io::Result<()> {
            let mut file = create_temp(&temp)?;
            file.write_all(F::to_json(&named).as_bytes())?;
            file.sync_all()?;
            fs::rename(&temp, &path)
        };
        write().map_err(|e| {
            // Limpieza de mejor esfuerzo: el temporal no debe quedarse si falló el rename.
            let _ = fs::remove_file(&temp);
            PresetError::io(&e)
        })?;
        Ok(path)
    }
}

/// Crea el archivo temporal en exclusiva. Si quedó uno de un guardado interrumpido (o alguien
/// dejó algo en esa ruta) se elimina la entrada —sin seguirla— y se reintenta una vez.
pub(crate) fn create_temp(temp: &Path) -> std::io::Result<fs::File> {
    let create = || {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(temp)
    };
    match create() {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            fs::remove_file(temp)?;
            create()
        }
        result => result,
    }
}

/// Carga un preset de Sinte desde una ruta (`.json`), con el límite de tamaño.
///
/// # Errors
/// Archivo inexistente, demasiado grande, ilegible o con formato incorrecto.
pub fn load_path(path: &Path) -> Result<DecodedOf<crate::Preset>, PresetError> {
    load_path_as::<SinteFormat>(path)
}

/// Carga un preset del formato `F` desde una ruta (`.json`), con el límite de tamaño.
///
/// # Errors
/// Archivo inexistente, demasiado grande, ilegible o con formato incorrecto.
pub fn load_path_as<F: PresetFormat>(path: &Path) -> Result<DecodedOf<F::Preset>, PresetError> {
    let file = fs::File::open(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => PresetError::NotFound,
        // En Windows abrir un directorio falla con «acceso denegado» en vez de abrirse:
        // se trata igual que en Unix (no es un archivo de preset).
        _ if path.is_dir() => PresetError::NotFound,
        _ => PresetError::io(&e),
    })?;
    // Metadatos del descriptor ya abierto (no de la ruta): sin carrera comprobar/usar.
    let metadata = file.metadata().map_err(|e| PresetError::io(&e))?;
    if !metadata.is_file() {
        return Err(PresetError::NotFound);
    }
    if metadata.len() > MAX_PRESET_BYTES {
        return Err(PresetError::TooLarge);
    }
    // Lectura acotada: aunque el archivo crezca mientras se lee, nunca se cargan más de
    // `MAX_PRESET_BYTES` (+1 para detectar el exceso).
    let mut text = String::new();
    file.take(MAX_PRESET_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| PresetError::io(&e))?;
    let mut decoded = F::from_json(&text)?;
    if F::name(&decoded.preset).is_empty() {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        F::set_name(&mut decoded.preset, stem.to_owned());
    }
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use crate::format::{Preset, from_json, to_json};
    use sinte_core::ParamId;

    #[test]
    fn name_validation() {
        assert_eq!(
            validate_name("  Pluck Bass (v2) "),
            Ok("Pluck Bass (v2)".into())
        );
        assert_eq!(validate_name("Pad ñandú"), Ok("Pad ñandú".into()));
        for bad in [
            "",
            "   ",
            "../etc/passwd",
            "a/b",
            "a\\b",
            ".hidden",
            "trailing.",
            "con",
            "LPT1.txt",
            "tab\there",
            "nul",
            "x:y",
            "COM0",
            "lpt0",
            "COM¹",
            "Lpt³.bak",
        ] {
            assert!(validate_name(bad).is_err(), "{bad:?}");
        }
        // Parecidos a un nombre reservado, pero válidos.
        for good in ["COM", "COM10", "LPT", "CONSOLE", "COMA", "NULL"] {
            assert!(validate_name(good).is_ok(), "{good:?}");
        }
        assert!(validate_name(&"x".repeat(48)).is_ok());
        assert!(validate_name(&"x".repeat(49)).is_err());
    }

    #[test]
    fn dir_follows_env_override_then_platform() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |key: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| OsString::from(v))
            }
        };
        assert_eq!(
            dir_from_env(env(&[("SINTE_PRESET_DIR", "/p"), ("HOME", "/h")])),
            Some(PathBuf::from("/p"))
        );
        assert_eq!(dir_from_env(env(&[("SINTE_PRESET_DIR", "")])), None);
        if cfg!(all(unix, not(target_os = "macos"))) {
            assert_eq!(
                dir_from_env(env(&[("HOME", "/h")])),
                Some(PathBuf::from("/h/.config/sinte/presets"))
            );
            assert_eq!(
                dir_from_env(env(&[("HOME", "/h"), ("XDG_CONFIG_HOME", "/x")])),
                Some(PathBuf::from("/x/sinte/presets"))
            );
        }
    }

    #[test]
    fn save_list_load_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = PresetLibrary::new(tmp.path().join("presets"));
        assert_eq!(lib.list(), Ok(Vec::new()), "directorio inexistente ⇒ vacío");
        let mut p = Preset::defaults("zeta");
        p.set(ParamId::Cutoff, 777.0);
        lib.save(&p).unwrap();
        lib.save(&Preset::defaults("Alfa")).unwrap();
        assert_eq!(lib.list().unwrap(), ["Alfa", "zeta"]);
        assert!(lib.exists("zeta") && !lib.exists("nada"));
        let back = lib.load("zeta").unwrap();
        assert_eq!(back.preset, p);
        // Sobrescribir.
        p.set(ParamId::Cutoff, 999.0);
        lib.save(&p).unwrap();
        assert!((lib.load("zeta").unwrap().preset.get(ParamId::Cutoff) - 999.0).abs() < 1e-3);
        // Sin temporales sueltos.
        let leftovers = fs::read_dir(lib.dir()).unwrap().count();
        assert_eq!(leftovers, 2);
    }

    #[test]
    fn listing_ignores_foreign_files_and_bad_names() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = PresetLibrary::new(tmp.path());
        fs::write(tmp.path().join("notas.txt"), "x").unwrap();
        fs::write(tmp.path().join("con.json"), "{}").unwrap();
        fs::create_dir(tmp.path().join("carpeta.json")).unwrap();
        lib.save(&Preset::defaults("Bueno")).unwrap();
        assert_eq!(lib.list().unwrap(), ["Bueno"]);
    }

    #[test]
    fn load_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = PresetLibrary::new(tmp.path());
        assert_eq!(lib.load("nada"), Err(PresetError::NotFound));
        assert!(matches!(lib.load("../x"), Err(PresetError::InvalidName(_))));
        fs::write(tmp.path().join("roto.json"), "{ no es json").unwrap();
        assert!(matches!(lib.load("roto"), Err(PresetError::Json(..))));
        fs::write(tmp.path().join("enorme.json"), " ".repeat(70_000)).unwrap();
        assert_eq!(lib.load("enorme"), Err(PresetError::TooLarge));
    }

    #[test]
    fn invalid_name_is_not_saved() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = PresetLibrary::new(tmp.path());
        assert!(lib.save(&Preset::defaults("../fuera")).is_err());
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
    }

    #[test]
    fn save_replaces_a_stale_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let lib = PresetLibrary::new(dir.path());
        let temp = dir.path().join(".Bajo.json.tmp");
        fs::write(&temp, "restos de un guardado interrumpido").unwrap();
        lib.save(&Preset::defaults("Bajo")).unwrap();
        assert!(!temp.exists(), "el temporal no se queda");
        assert_eq!(lib.load("Bajo").unwrap().preset.name, "Bajo");
    }

    #[cfg(unix)]
    #[test]
    fn save_never_writes_through_a_planted_symlink() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let victim = outside.path().join("victima.txt");
        fs::write(&victim, "intacto").unwrap();
        let lib = PresetLibrary::new(dir.path());
        std::os::unix::fs::symlink(&victim, dir.path().join(".Bajo.json.tmp")).unwrap();
        lib.save(&Preset::defaults("Bajo")).unwrap();
        assert_eq!(fs::read_to_string(&victim).unwrap(), "intacto");
        assert!(lib.exists("Bajo"));
    }

    #[test]
    fn load_path_rejects_directories_and_oversized_files() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load_path(dir.path()), Err(PresetError::NotFound));
        let big = dir.path().join("grande.json");
        let size = usize::try_from(MAX_PRESET_BYTES).unwrap() + 1;
        fs::write(&big, vec![b' '; size]).unwrap();
        assert_eq!(load_path(&big), Err(PresetError::TooLarge));
    }
}
