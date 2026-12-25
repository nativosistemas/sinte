//! Bancos de voz grabados (spec 023): fragmentos de un banco de UTAU ya leídos, su tabla de
//! unidades del español y el motor que los canta con TD-PSOLA.
//!
//! `sinte-core` no lee archivos: recibe alias decodificados, muestras y marcas en [`BankParts`]
//! (los arma `sinte-preset`). Todo lo de este módulo, salvo el motor, corre fuera del audio.

pub mod backend;
pub mod dual;
pub mod kana;
pub mod link;
pub mod maps;
pub mod pitch;
pub mod psola;
pub mod units;

pub use backend::BankBackend;
pub use dual::{DualBackend, EngineChoice};
pub use link::{BankLink, BankSender, bank_link};
pub use maps::{AliasScheme, detect_scheme};
pub use units::{Prev, UnitCue, UnitKey, Vowel};

use crate::constants::{
    BANK_ACTIVE_THRESHOLD, BANK_MAX_GAIN, BANK_TARGET_RMS, MAX_BANK_FRAGMENTS, MAX_BANK_PITCHES,
};
use std::collections::HashMap;
use std::fmt;
use units::{CODA_CLUSTERS, ONSET_CLUSTERS};

/// Marca de período: el centro de un grano.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    /// Posición absoluta en las muestras del banco.
    pub pos: u32,
    /// Período en muestras (distancia a la marca siguiente).
    pub period: u16,
    /// Zona sonora (si no, ruido con marcas fijas).
    pub voiced: bool,
}

/// Fragmento listo para cantar (`Copy`): todo en muestras de su propia frecuencia.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fragment {
    /// Comienzo en las muestras del banco.
    pub start: u32,
    /// Largo.
    pub len: u32,
    /// Zona fija (consonante) desde `start`: se canta a velocidad 1.
    pub fixed: u32,
    /// Desde `start` hasta el ancla (comienzo de la vocal del alias).
    pub preutterance: u32,
    /// Fundido con el fragmento anterior.
    pub overlap: u32,
    /// Rango en las marcas del banco: `(primera, cantidad)`.
    pub marks: (u32, u32),
    /// Frecuencia de muestreo del WAV de origen.
    pub rate_hz: u32,
    /// Altura media grabada, en Hz (0 si no tiene zona sonora).
    pub f0_hz: f32,
    /// Tono del banco multitono (0 si es monotono).
    pub pitch: u8,
}

/// Un fragmento tal como lo arma el lector, antes de validarlo.
#[derive(Debug, Clone, PartialEq)]
pub struct FragmentSpec {
    /// Alias sin prefijo ni sufijo de tono.
    pub alias: String,
    /// Tono.
    pub pitch: u8,
    /// Comienzo en `BankParts::samples`.
    pub start: u32,
    /// Largo.
    pub len: u32,
    /// Zona fija.
    pub fixed: u32,
    /// Pre-ataque.
    pub preutterance: u32,
    /// Solapamiento.
    pub overlap: u32,
    /// Frecuencia del WAV.
    pub rate_hz: u32,
    /// Marcas de período (posiciones absolutas en `samples`).
    pub marks: Vec<Mark>,
}

/// Todo lo que hace falta para armar un banco.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BankParts {
    /// Nombre (de `character.txt` o de la carpeta).
    pub name: String,
    /// Esquema forzado; `None` lo detecta por los alias.
    pub scheme: Option<AliasScheme>,
    /// Altura de cada tono, en Hz (vacío = monotono).
    pub pitches: Vec<f32>,
    /// Muestras mono de todos los WAV, concatenadas.
    pub samples: Vec<f32>,
    /// Fragmentos.
    pub fragments: Vec<FragmentSpec>,
}

/// No se pudo armar el banco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankBuildError {
    /// Ningún fragmento usable.
    Empty,
    /// Más fragmentos o tonos que el límite.
    TooLarge,
}

impl fmt::Display for BankBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "El banco no tiene ningún fragmento usable.",
            Self::TooLarge => "El banco tiene más fragmentos o tonos que el límite.",
        })
    }
}

impl std::error::Error for BankBuildError {}

/// Sin fragmento.
const NONE: u32 = u32::MAX;

/// Tabla de unidades de un tono (data-model, `UnitTable`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct UnitTable {
    onset: Box<[[u32; 2]]>,
    coda: Box<[u32]>,
    ending: [u32; 5],
}

fn onset_slot(prev: Prev, cluster: u8, vowel: Vowel) -> usize {
    (prev.index() * ONSET_CLUSTERS.len() + usize::from(cluster)) * 5 + vowel.index()
}

fn coda_slot(vowel: Vowel, cluster: u8) -> usize {
    vowel.index() * CODA_CLUSTERS.len() + usize::from(cluster)
}

/// Cobertura del español de un banco (para el informe).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnitReport {
    /// Esquema usado.
    pub scheme: Option<AliasScheme>,
    /// Ataques de comienzo de frase con fragmento exacto, con sustituto y sin fragmento.
    pub exact: usize,
    /// Con sustituto.
    pub substituted: usize,
    /// Sin fragmento.
    pub missing: usize,
    /// Ejemplos de sustituciones: `(contexto, alias usado)`, como mucho 40.
    pub substitutions: Vec<(String, String)>,
    /// Ejemplos de contextos sin fragmento, como mucho 40.
    pub missing_list: Vec<String>,
    /// Fragmentos descartados por inválidos.
    pub invalid: usize,
}

/// Banco de voz inmutable, listo para el motor.
#[derive(Debug)]
pub struct VoiceBank {
    name: String,
    scheme: AliasScheme,
    pitches: Box<[f32]>,
    samples: Box<[f32]>,
    fragments: Box<[Fragment]>,
    marks: Box<[Mark]>,
    tables: Box<[UnitTable]>,
    report: UnitReport,
}

/// Lleva la parte con sonido del banco a `BANK_TARGET_RMS` (no-RT, al cargar).
fn normalized(mut samples: Vec<f32>) -> Vec<f32> {
    let (mut sum, mut count) = (0.0f64, 0.0f64);
    for x in &samples {
        if x.abs() > BANK_ACTIVE_THRESHOLD {
            sum += f64::from(*x) * f64::from(*x);
            count += 1.0;
        }
    }
    if count < 1.0 {
        return samples;
    }
    let rms = (sum / count).sqrt();
    let wanted = f64::from(BANK_TARGET_RMS) / rms;
    let limit = f64::from(BANK_MAX_GAIN);
    // Ganancia acotada a [1/16, 16]: exacta en `f32`.
    #[allow(clippy::cast_possible_truncation)]
    let gain = wanted.clamp(1.0 / limit, limit) as f32;
    for x in &mut samples {
        *x *= gain;
    }
    samples
}

fn valid(spec: &FragmentSpec, samples: usize) -> bool {
    let end = u64::from(spec.start) + u64::from(spec.len);
    spec.len > 0
        && end <= samples as u64
        && spec.fixed <= spec.len
        && spec.preutterance <= spec.len
        && spec.rate_hz > 0
        && spec
            .marks
            .windows(2)
            .all(|w| w.first().map(|m| m.pos) < w.get(1).map(|m| m.pos))
        && spec
            .marks
            .iter()
            .all(|m| m.pos >= spec.start && u64::from(m.pos) < end && m.period > 0)
}

impl VoiceBank {
    /// Valida los fragmentos (los inválidos se cuentan en el informe) y arma las tablas.
    ///
    /// # Errors
    /// [`BankBuildError`].
    #[allow(clippy::too_many_lines)] // validación fragmento a fragmento, lineal
    pub fn new(parts: BankParts) -> Result<Self, BankBuildError> {
        if parts.fragments.len() > MAX_BANK_FRAGMENTS || parts.pitches.len() > MAX_BANK_PITCHES {
            return Err(BankBuildError::TooLarge);
        }
        let pitch_count = parts.pitches.len().max(1);
        let mut fragments = Vec::with_capacity(parts.fragments.len());
        let mut aliases: Vec<HashMap<String, u32>> = vec![HashMap::new(); pitch_count];
        let mut marks = Vec::new();
        let mut invalid = 0;
        for spec in &parts.fragments {
            let pitch = usize::from(spec.pitch);
            if pitch >= pitch_count || !valid(spec, parts.samples.len()) {
                invalid += 1;
                continue;
            }
            let (Ok(first), Ok(count), Ok(index)) = (
                u32::try_from(marks.len()),
                u32::try_from(spec.marks.len()),
                u32::try_from(fragments.len()),
            ) else {
                return Err(BankBuildError::TooLarge);
            };
            let Some(table) = aliases.get_mut(pitch) else {
                continue;
            };
            if table.contains_key(&spec.alias) {
                continue;
            }
            table.insert(spec.alias.clone(), index);
            marks.extend_from_slice(&spec.marks);
            fragments.push(Fragment {
                start: spec.start,
                len: spec.len,
                fixed: spec.fixed,
                preutterance: spec.preutterance,
                overlap: spec
                    .overlap
                    .min(spec.preutterance.saturating_add(spec.fixed)),
                marks: (first, count),
                rate_hz: spec.rate_hz,
                f0_hz: f0_of(&spec.marks, spec.rate_hz),
                pitch: spec.pitch,
            });
        }
        if fragments.is_empty() {
            return Err(BankBuildError::Empty);
        }
        let scheme = parts.scheme.unwrap_or_else(|| {
            detect_scheme(aliases.iter().flat_map(|t| t.keys().map(String::as_str)))
        });
        let mut report = UnitReport {
            scheme: Some(scheme),
            invalid,
            ..UnitReport::default()
        };
        let base = aliases.first().cloned().unwrap_or_default();
        let tables = aliases
            .iter()
            .enumerate()
            .map(|(i, own)| build_table(scheme, own, &base, (i == 0).then_some(&mut report)))
            .collect();
        Ok(Self {
            name: parts.name,
            scheme,
            pitches: parts.pitches.into_boxed_slice(),
            samples: normalized(parts.samples).into_boxed_slice(),
            fragments: fragments.into_boxed_slice(),
            marks: marks.into_boxed_slice(),
            tables,
            report,
        })
    }

    /// Nombre.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Esquema de alias.
    pub const fn scheme(&self) -> AliasScheme {
        self.scheme
    }

    /// Fragmentos usables.
    pub fn fragment_count(&self) -> usize {
        self.fragments.len()
    }

    /// Cobertura del español.
    pub const fn report(&self) -> &UnitReport {
        &self.report
    }

    /// Muestras del banco.
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// Marcas de un fragmento.
    pub fn marks_of(&self, fragment: &Fragment) -> &[Mark] {
        let (first, count) = fragment.marks;
        let (first, count) = (first as usize, count as usize);
        self.marks.get(first..first + count).unwrap_or(&[])
    }

    /// Tono más cercano a `f0_hz` (0 en bancos monotono).
    pub fn pitch_for(&self, f0_hz: f64) -> u8 {
        let mut best = (0usize, f64::INFINITY);
        for (i, p) in self.pitches.iter().enumerate() {
            let d = (f64::from(*p).max(1.0).log2() - f0_hz.max(1.0).log2()).abs();
            if d < best.1 {
                best = (i, d);
            }
        }
        u8::try_from(best.0).unwrap_or(0)
    }

    /// Fragmentos de una unidad en un tono: `[VC previo, principal]`.
    pub fn fragments_for(&self, pitch: u8, key: UnitKey) -> [Option<&Fragment>; 2] {
        let Some(table) = self
            .tables
            .get(usize::from(pitch))
            .or_else(|| self.tables.first())
        else {
            return [None, None];
        };
        let get = |i: u32| {
            (i != NONE)
                .then(|| self.fragments.get(i as usize))
                .flatten()
        };
        match key {
            UnitKey::Onset {
                prev,
                cluster,
                vowel,
            } => {
                let [lead, main] = table
                    .onset
                    .get(onset_slot(prev, cluster, vowel))
                    .copied()
                    .unwrap_or([NONE; 2]);
                [get(lead), get(main)]
            }
            UnitKey::Coda { vowel, cluster } => [
                None,
                get(table
                    .coda
                    .get(coda_slot(vowel, cluster))
                    .copied()
                    .unwrap_or(NONE)),
            ],
            UnitKey::Ending { vowel } => [
                None,
                get(table.ending.get(vowel.index()).copied().unwrap_or(NONE)),
            ],
        }
    }
}

fn f0_of(marks: &[Mark], rate_hz: u32) -> f32 {
    let voiced: Vec<f32> = marks
        .iter()
        .filter(|m| m.voiced)
        .map(|m| f32::from(m.period))
        .collect();
    if voiced.is_empty() {
        return 0.0;
    }
    let mean =
        voiced.iter().sum::<f32>() / f32::from(u16::try_from(voiced.len()).unwrap_or(u16::MAX));
    #[allow(clippy::cast_precision_loss)] // frecuencias de muestreo ≤ 192 kHz: exactas en f32
    let rate = rate_hz as f32;
    rate / mean.max(1.0)
}

/// Primer candidato que existe: `(índice, exacto, alias)`.
fn pick(
    candidates: &[maps::Candidate],
    own: &HashMap<String, u32>,
    base: &HashMap<String, u32>,
) -> Option<(u32, bool, String)> {
    candidates.iter().find_map(|c| {
        own.get(&c.alias)
            .or_else(|| base.get(&c.alias))
            .map(|i| (*i, c.exact, c.alias.clone()))
    })
}

fn cluster_name(phones: &[crate::singer::phones::Phone]) -> String {
    phones
        .iter()
        .map(|p| p.ipa(crate::singer::phones::Dialect::Neutro))
        .collect()
}

#[allow(clippy::too_many_lines)] // una pasada por unidad y esquema, lineal
fn build_table(
    scheme: AliasScheme,
    own: &HashMap<String, u32>,
    base: &HashMap<String, u32>,
    mut report: Option<&mut UnitReport>,
) -> UnitTable {
    let mut onset = vec![[NONE; 2]; Prev::COUNT * ONSET_CLUSTERS.len() * 5];
    for prev in Prev::ALL {
        for (cluster, phones) in ONSET_CLUSTERS.iter().enumerate() {
            let cluster_u8 = u8::try_from(cluster).unwrap_or(0);
            for vowel in Vowel::ALL {
                let key = UnitKey::Onset {
                    prev,
                    cluster: cluster_u8,
                    vowel,
                };
                let c = maps::candidates(scheme, key);
                let main = pick(&c.main, own, base);
                let lead = pick(&c.lead, own, base);
                if let Some(slot) = onset.get_mut(onset_slot(prev, cluster_u8, vowel)) {
                    *slot = [
                        lead.as_ref().map_or(NONE, |l| l.0),
                        main.as_ref().map_or(NONE, |m| m.0),
                    ];
                }
                if prev == Prev::Silence
                    && let Some(r) = report.as_deref_mut()
                {
                    let context = format!("{}{}", cluster_name(phones), vowel.letter());
                    match main {
                        Some((_, true, _)) => r.exact += 1,
                        Some((_, false, alias)) => {
                            r.substituted += 1;
                            if r.substitutions.len() < 40 {
                                r.substitutions.push((context, alias));
                            }
                        }
                        None => {
                            r.missing += 1;
                            if r.missing_list.len() < 40 {
                                r.missing_list.push(context);
                            }
                        }
                    }
                }
            }
        }
    }
    let mut coda = vec![NONE; 5 * CODA_CLUSTERS.len()];
    for vowel in Vowel::ALL {
        for cluster in 1..CODA_CLUSTERS.len() {
            let cluster = u8::try_from(cluster).unwrap_or(0);
            let c = maps::candidates(scheme, UnitKey::Coda { vowel, cluster });
            if let (Some(slot), Some(found)) = (
                coda.get_mut(coda_slot(vowel, cluster)),
                pick(&c.main, own, base),
            ) {
                *slot = found.0;
            }
        }
    }
    let mut ending = [NONE; 5];
    for (slot, vowel) in ending.iter_mut().zip(Vowel::ALL) {
        let c = maps::candidates(scheme, UnitKey::Ending { vowel });
        if let Some(found) = pick(&c.main, own, base) {
            *slot = found.0;
        }
    }
    UnitTable {
        onset: onset.into_boxed_slice(),
        coda: coda.into_boxed_slice(),
        ending,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::singer::phones::Phone;
    use units::{coda_index, onset_index};

    fn spec(alias: &str, start: u32) -> FragmentSpec {
        FragmentSpec {
            alias: alias.to_owned(),
            pitch: 0,
            start,
            len: 100,
            fixed: 20,
            preutterance: 30,
            overlap: 10,
            rate_hz: 44_100,
            marks: vec![Mark {
                pos: start + 50,
                period: 100,
                voiced: true,
            }],
        }
    }

    fn bank(aliases: &[&str]) -> VoiceBank {
        let fragments = aliases
            .iter()
            .enumerate()
            .map(|(i, a)| spec(a, u32::try_from(i * 100).unwrap()))
            .collect();
        VoiceBank::new(BankParts {
            name: "prueba".into(),
            scheme: None,
            pitches: vec![],
            samples: vec![0.0; aliases.len() * 100],
            fragments,
        })
        .unwrap()
    }

    #[test]
    fn units_resolve_to_fragments() {
        let b = bank(&["- か", "a ka", "a s", "- る", "a R"]);
        assert_eq!(b.scheme(), AliasScheme::Cv);
        let ka = UnitKey::Onset {
            prev: Prev::Silence,
            cluster: onset_index(&[Phone::K]),
            vowel: Vowel::A,
        };
        let [lead, main] = b.fragments_for(0, ka);
        assert!(lead.is_none());
        assert_eq!(main.unwrap().start, 0);
        assert!(b.report().exact > 0);
        let b = VoiceBank::new(BankParts {
            scheme: Some(AliasScheme::JaVcv),
            ..BankParts {
                name: "x".into(),
                scheme: None,
                pitches: vec![],
                samples: vec![0.0; 500],
                fragments: ["- か", "a ka", "a s", "- る", "a R"]
                    .iter()
                    .enumerate()
                    .map(|(i, a)| spec(a, u32::try_from(i * 100).unwrap()))
                    .collect(),
            }
        })
        .unwrap();
        let aka = UnitKey::Onset {
            prev: Prev::Vowel(Vowel::A),
            cluster: onset_index(&[Phone::K]),
            vowel: Vowel::A,
        };
        assert_eq!(b.fragments_for(0, aka)[1].unwrap().start, 100);
        let coda = UnitKey::Coda {
            vowel: Vowel::A,
            cluster: coda_index(&[Phone::S]),
        };
        assert_eq!(b.fragments_for(0, coda)[1].unwrap().start, 200);
        let lu = UnitKey::Onset {
            prev: Prev::Silence,
            cluster: onset_index(&[Phone::L]),
            vowel: Vowel::U,
        };
        assert_eq!(b.fragments_for(0, lu)[1].unwrap().start, 300);
        assert!(
            b.report()
                .substitutions
                .iter()
                .any(|(c, a)| c == "lu" && a == "- る")
        );
        assert_eq!(
            b.fragments_for(0, UnitKey::Ending { vowel: Vowel::A })[1]
                .unwrap()
                .start,
            400
        );
    }

    #[test]
    fn invalid_fragments_are_dropped() {
        let mut bad = spec("- か", 0);
        bad.len = 10_000;
        let r = VoiceBank::new(BankParts {
            name: "x".into(),
            scheme: None,
            pitches: vec![],
            samples: vec![0.0; 100],
            fragments: vec![bad, spec("- さ", 0)],
        })
        .unwrap();
        assert_eq!((r.fragment_count(), r.report().invalid), (1, 1));
        assert_eq!(
            VoiceBank::new(BankParts::default()).unwrap_err(),
            BankBuildError::Empty
        );
    }

    #[test]
    fn nearest_pitch() {
        let mut parts = BankParts {
            name: "x".into(),
            scheme: None,
            pitches: vec![220.0, 440.0],
            samples: vec![0.0; 100],
            fragments: vec![spec("ka", 0)],
        };
        parts.fragments.push(FragmentSpec {
            pitch: 1,
            ..spec("ka", 0)
        });
        let b = VoiceBank::new(parts).unwrap();
        assert_eq!(b.pitch_for(250.0), 0);
        assert_eq!(b.pitch_for(400.0), 1);
    }
}
