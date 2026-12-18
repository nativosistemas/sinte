//! Carga de un banco de UTAU (contracts/oto-format.md): `oto.ini`, WAV, `.frq`, `prefix.map`,
//! `character.txt` y `readme.txt`. Corre fuera del audio; todo lo que viene del banco es entrada
//! no confiable.

use super::files::{BankFiles, DirFiles, FileIssue};
use super::oto::{OtoEntry, parse_line, safe_name};
use super::text::{clean, decode};
use super::{frq, prefix};
use crate::sampler::wav::read_wav;
use sinte_core::constants::{MAX_BANK_WAV_BYTES, MAX_FRAGMENT_MS, MAX_SAMPLE_FILE_BYTES};
use sinte_core::singer::bank::UnitReport;
use sinte_core::singer::bank::pitch::{period_marks, yin_f0};
use sinte_core::singer::{AliasScheme, BankParts, FragmentSpec, Mark, VoiceBank};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;
use web_time::Instant;

/// Tramo de la curva de altura analizada con YIN, en muestras.
const YIN_HOP: usize = 256;
/// Avisos que se guardan (el resto se cuenta).
const MAX_WARNINGS: usize = 100;
/// Bytes máximos de `character.txt`, `readme.txt` y `prefix.map`.
const MAX_TEXT_BYTES: u64 = 64 * 1024;
/// Bytes máximos de un `oto.ini`.
const MAX_OTO_BYTES: u64 = 4 * 1024 * 1024;
/// Bytes máximos de la atribución que se muestra.
const MAX_ATTRIBUTION_BYTES: usize = 4096;

/// El banco no se pudo usar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankError {
    /// No existe la carpeta.
    NotFound,
    /// Ningún `oto.ini`.
    NoOto,
    /// Más WAV que el límite.
    TooLarge,
    /// Ningún fragmento usable.
    Empty,
    /// El `.zip` no es válido.
    Zip,
}

impl BankError {
    /// Clave estable para los logs.
    pub const fn kind(self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::NoOto => "no_oto",
            Self::TooLarge => "too_large",
            Self::Empty => "empty",
            Self::Zip => "zip",
        }
    }
}

impl fmt::Display for BankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotFound => "No se encontró el banco.",
            Self::NoOto => "La carpeta no tiene ningún oto.ini.",
            Self::TooLarge => "El banco pasa el límite de 512 MiB.",
            Self::Empty => "El banco no tiene ningún fragmento usable.",
            Self::Zip => "El archivo no es un .zip válido.",
        })
    }
}

impl std::error::Error for BankError {}

/// Aviso de carga (el banco se usa igual).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BankWarning {
    /// Línea de `oto.ini` que no se entiende.
    BadLine {
        /// Archivo.
        file: String,
        /// Número de línea (desde 1).
        line: usize,
    },
    /// El WAV de un alias no existe.
    MissingWav {
        /// Alias.
        alias: String,
    },
    /// Nombre que sale de la carpeta.
    OutsideFolder {
        /// Archivo.
        file: String,
    },
    /// WAV ilegible.
    BadWav {
        /// Archivo.
        file: String,
    },
    /// Fragmento fuera del WAV o demasiado largo.
    BadFragment {
        /// Alias.
        alias: String,
    },
    /// Alias repetido.
    Duplicate {
        /// Alias.
        alias: String,
    },
    /// Caracteres que no se pudieron leer.
    Undecodable {
        /// Archivo.
        file: String,
    },
}

impl fmt::Display for BankWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadLine { file, line } => write!(f, "Línea {line} de {file}: no se entiende."),
            Self::MissingWav { alias } => write!(f, "Falta el WAV de «{alias}»."),
            Self::OutsideFolder { file } => {
                write!(f, "Se ignoró «{file}»: está fuera de la carpeta del banco.")
            }
            Self::BadWav { file } => write!(f, "«{file}» no es un WAV válido."),
            Self::BadFragment { alias } => {
                write!(
                    f,
                    "El fragmento «{alias}» queda fuera de su WAV o es demasiado largo."
                )
            }
            Self::Duplicate { alias } => {
                write!(f, "El alias «{alias}» está repetido; se usa el primero.")
            }
            Self::Undecodable { file } => {
                write!(f, "{file} tiene caracteres que no se pudieron leer.")
            }
        }
    }
}

/// Informe de carga.
#[derive(Debug, Clone, Default)]
pub struct BankReport {
    /// Nombre del banco.
    pub name: String,
    /// Esquema usado.
    pub scheme: Option<AliasScheme>,
    /// Tonos (1 si es monotono).
    pub pitches: usize,
    /// Fragmentos usables.
    pub fragments: usize,
    /// Líneas o fragmentos descartados.
    pub skipped: usize,
    /// Cobertura del español.
    pub units: UnitReport,
    /// Avisos (como mucho 100).
    pub warnings: Vec<BankWarning>,
    /// Avisos que no entraron en la lista.
    pub more_warnings: usize,
    /// Texto de `character.txt` y `readme.txt`.
    pub attribution: String,
    /// Bytes de WAV leídos.
    pub bytes: u64,
    /// Tiempo de carga.
    pub elapsed_ms: u64,
}

impl BankReport {
    fn warn(&mut self, w: BankWarning) {
        if self.warnings.len() < MAX_WARNINGS {
            self.warnings.push(w);
        } else {
            self.more_warnings += 1;
        }
    }
}

/// Banco cargado y su informe.
#[derive(Debug, Clone)]
pub struct LoadedBank {
    /// Banco listo para el motor.
    pub bank: Arc<VoiceBank>,
    /// Informe.
    pub report: BankReport,
}

/// Carga un banco de una carpeta. `origin` va en los logs (`cli`, `gui`, `score`…).
///
/// # Errors
/// [`BankError`].
pub fn load_bank(
    dir: &Path,
    scheme: Option<AliasScheme>,
    origin: &'static str,
) -> Result<LoadedBank, BankError> {
    let Some(files) = DirFiles::open(dir) else {
        tracing::warn!(event = "bank_rejected", reason = "not_found", origin);
        return Err(BankError::NotFound);
    };
    load_from(&files, scheme, origin)
}

/// WAV ya leído.
struct Wav {
    base: u32,
    len: u32,
    rate: u32,
    marks: Vec<Mark>,
}

/// Carga un banco de cualquier origen.
///
/// # Errors
/// [`BankError`].
pub fn load_from(
    files: &dyn BankFiles,
    scheme: Option<AliasScheme>,
    origin: &'static str,
) -> Result<LoadedBank, BankError> {
    let started = Instant::now();
    let result = load_inner(files, scheme);
    match &result {
        Ok(loaded) => {
            let r = &loaded.report;
            tracing::info!(
                event = "bank_loaded",
                name = %r.name,
                scheme = r.scheme.map_or("", AliasScheme::key),
                pitches = r.pitches,
                fragments = r.fragments,
                skipped = r.skipped,
                warnings = r.warnings.len() + r.more_warnings,
                bytes = r.bytes,
                elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
                origin,
            );
        }
        Err(e) => tracing::warn!(event = "bank_rejected", reason = e.kind(), origin),
    }
    result.map(|mut loaded| {
        loaded.report.elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        loaded
    })
}

fn load_inner(files: &dyn BankFiles, scheme: Option<AliasScheme>) -> Result<LoadedBank, BankError> {
    let mut report = BankReport::default();
    let otos = files.oto_files();
    if otos.is_empty() {
        return Err(BankError::NoOto);
    }
    let variants = files
        .read("prefix.map", MAX_TEXT_BYTES)
        .map(|b| prefix::parse(&decode(&b).0))
        .unwrap_or_default();
    let entries = read_entries(files, &otos, &mut report);
    let (samples, fragments) = read_fragments(files, &entries, &variants, &mut report)?;
    let mut seen: HashSet<(u8, String)> = HashSet::new();
    for f in &fragments {
        if !seen.insert((f.pitch, f.alias.clone())) {
            report.warn(BankWarning::Duplicate {
                alias: f.alias.clone(),
            });
        }
    }
    let character = files
        .read("character.txt", MAX_TEXT_BYTES)
        .map(|b| decode(&b).0)
        .unwrap_or_default();
    let readme = files
        .read("readme.txt", MAX_TEXT_BYTES)
        .map(|b| decode(&b).0)
        .unwrap_or_default();
    let name = character
        .lines()
        .find_map(|l| l.strip_prefix("name="))
        .map_or_else(|| files.folder_name(), |n| clean(n, 64));
    report.attribution = clean(&format!("{character}\n\n{readme}"), MAX_ATTRIBUTION_BYTES);
    report.name = clean(&name, 64);
    report.pitches = variants.len().max(1);
    let bank = VoiceBank::new(BankParts {
        name: report.name.clone(),
        scheme,
        pitches: variants.iter().map(|v| v.hz).collect(),
        samples,
        fragments,
    })
    .map_err(|_| BankError::Empty)?;
    report.fragments = bank.fragment_count();
    report.scheme = Some(bank.scheme());
    report.units = bank.report().clone();
    report.skipped += report.units.invalid;
    Ok(LoadedBank {
        bank: Arc::new(bank),
        report,
    })
}

/// Lee las líneas de todos los oto.ini: (carpeta, entrada) en orden.
fn read_entries(
    files: &dyn BankFiles,
    otos: &[String],
    report: &mut BankReport,
) -> Vec<(String, OtoEntry)> {
    let mut entries: Vec<(String, OtoEntry)> = Vec::new();
    for oto in otos {
        let folder = oto.rsplit_once('/').map_or("", |(d, _)| d).to_owned();
        let Ok(bytes) = files.read(oto, MAX_OTO_BYTES) else {
            continue;
        };
        let (text, had_errors) = decode(&bytes);
        if had_errors {
            report.warn(BankWarning::Undecodable { file: oto.clone() });
        }
        for (n, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            if let Some(e) = parse_line(line) {
                entries.push((folder.clone(), e));
            } else {
                report.skipped += 1;
                report.warn(BankWarning::BadLine {
                    file: oto.clone(),
                    line: n + 1,
                });
            }
        }
    }
    entries
}

/// Lee los WAV y arma los fragmentos de cada entrada.
fn read_fragments(
    files: &dyn BankFiles,
    entries: &[(String, OtoEntry)],
    variants: &[prefix::PitchVariant],
    report: &mut BankReport,
) -> Result<(Vec<f32>, Vec<FragmentSpec>), BankError> {
    let mut samples: Vec<f32> = Vec::new();
    let mut wavs: HashMap<String, Option<Wav>> = HashMap::new();
    let mut fragments = Vec::new();
    for (folder, e) in entries {
        let rel = if folder.is_empty() {
            e.wav.clone()
        } else {
            format!("{folder}/{}", e.wav)
        };
        if !safe_name(&e.wav) || !safe_name(&rel) {
            report.skipped += 1;
            report.warn(BankWarning::OutsideFolder {
                file: e.wav.clone(),
            });
            continue;
        }
        if !wavs.contains_key(&rel) {
            let wav = read_one(files, &rel, &mut samples, report)?;
            wavs.insert(rel.clone(), wav);
        }
        let Some(Some(wav)) = wavs.get(&rel) else {
            report.skipped += 1;
            continue;
        };
        let (pitch, alias) = prefix::split(&e.alias, variants);
        if let Some(spec) = fragment(e, wav, alias, pitch) {
            fragments.push(spec);
        } else {
            report.skipped += 1;
            report.warn(BankWarning::BadFragment {
                alias: e.alias.clone(),
            });
        }
    }
    Ok((samples, fragments))
}

/// Lee un WAV y su curva de altura y lo agrega a `samples`. `Ok(None)` si el WAV falta o es
/// inválido (aviso); `Err` si se pasa el límite del banco.
fn read_one(
    files: &dyn BankFiles,
    rel: &str,
    samples: &mut Vec<f32>,
    report: &mut BankReport,
) -> Result<Option<Wav>, BankError> {
    let bytes = match files.read(rel, MAX_SAMPLE_FILE_BYTES) {
        Ok(b) => b,
        Err(FileIssue::Outside) => {
            report.warn(BankWarning::OutsideFolder {
                file: rel.to_owned(),
            });
            return Ok(None);
        }
        Err(FileIssue::TooLarge) => return Err(BankError::TooLarge),
        Err(_) => {
            report.warn(BankWarning::MissingWav {
                alias: rel.to_owned(),
            });
            return Ok(None);
        }
    };
    report.bytes += bytes.len() as u64;
    if report.bytes > MAX_BANK_WAV_BYTES {
        return Err(BankError::TooLarge);
    }
    let Ok(buffer) = read_wav(Cursor::new(&bytes), bytes.len() as u64, rel) else {
        report.warn(BankWarning::BadWav {
            file: rel.to_owned(),
        });
        return Ok(None);
    };
    let frames = buffer.frames() as usize;
    let mono: Vec<f32> = (0..frames)
        .map(|i| {
            let f = buffer.frame(i);
            f32::midpoint(f.l, f.r)
        })
        .collect();
    let rate = buffer.sample_rate_hz();
    let stem = rel
        .strip_suffix(".wav")
        .or_else(|| rel.strip_suffix(".WAV"))
        .unwrap_or(rel);
    let curve = files
        .read(&format!("{stem}_wav.frq"), MAX_SAMPLE_FILE_BYTES)
        .ok()
        .and_then(|b| frq::parse(&b, mono.len()));
    let (f0, hop) = match curve {
        Some(c) => (c.f0, c.hop),
        None => (yin_f0(&mono, rate, YIN_HOP), YIN_HOP),
    };
    let (Ok(base), Ok(len)) = (u32::try_from(samples.len()), u32::try_from(mono.len())) else {
        return Err(BankError::TooLarge);
    };
    let marks = period_marks(&mono, rate, &f0, hop, base);
    samples.extend_from_slice(&mono);
    Ok(Some(Wav {
        base,
        len,
        rate,
        marks,
    }))
}

/// Milisegundos a muestras de `rate` (redondeo hacia abajo, no negativo).
fn ms_to_samples(ms: f64, rate: u32) -> Option<u32> {
    let v = (ms * f64::from(rate) / 1000.0).floor();
    // Valores comprobados finitos y acotados antes de convertir.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let r = (v.is_finite() && v >= 0.0 && v <= f64::from(u32::MAX)).then_some(v as u32);
    r
}

fn fragment(e: &OtoEntry, wav: &Wav, alias: &str, pitch: usize) -> Option<FragmentSpec> {
    let rate = wav.rate;
    let start = ms_to_samples(e.offset_ms, rate)?;
    let end = if e.cutoff_ms < 0.0 {
        start.checked_add(ms_to_samples(-e.cutoff_ms, rate)?)?
    } else if e.cutoff_ms > 0.0 {
        wav.len.checked_sub(ms_to_samples(e.cutoff_ms, rate)?)?
    } else {
        wav.len
    };
    if end <= start || end > wav.len {
        return None;
    }
    let len = end - start;
    if f64::from(len) * 1000.0 / f64::from(rate) > MAX_FRAGMENT_MS {
        return None;
    }
    let abs_start = wav.base.checked_add(start)?;
    let abs_end = wav.base.checked_add(end)?;
    let marks: Vec<Mark> = wav
        .marks
        .iter()
        .filter(|m| m.pos >= abs_start && m.pos < abs_end)
        .copied()
        .collect();
    Some(FragmentSpec {
        alias: alias.to_owned(),
        pitch: u8::try_from(pitch).ok()?,
        start: abs_start,
        len,
        fixed: ms_to_samples(e.consonant_ms, rate)?.min(len),
        preutterance: ms_to_samples(e.preutterance_ms, rate)?.min(len),
        overlap: ms_to_samples(e.overlap_ms, rate)?.min(len),
        rate_hz: rate,
        marks,
    })
}
