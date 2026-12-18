//! Mapas de alias (research R4, contracts/alias-maps.md): cómo se escribe cada contexto del
//! español en los alias de un banco. Se usan al cargar el banco, fuera del audio.

use super::kana::kana;
use super::units::{CODA_CLUSTERS, ONSET_CLUSTERS, Prev, UnitKey, Vowel};
use crate::singer::phones::Phone;

/// Esquema de alias de un banco.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AliasScheme {
    /// VCCV en español (el «ES VCCV» de OpenUtau): `-ka`, `ka`, `a k`, `a-`.
    EsVccv,
    /// VCV japonés, con extras en español: `a ka`, `- か`, `a k`, `tra2`.
    JaVcv,
    /// CV simple: `ka`, `- ka`.
    Cv,
}

impl AliasScheme {
    /// Clave estable (archivos y CLI).
    pub const fn key(self) -> &'static str {
        match self {
            Self::EsVccv => "es-vccv",
            Self::JaVcv => "ja-vcv",
            Self::Cv => "cv",
        }
    }

    /// Esquema de una clave.
    pub fn from_key(key: &str) -> Option<Self> {
        [Self::EsVccv, Self::JaVcv, Self::Cv]
            .into_iter()
            .find(|s| s.key() == key)
    }
}

/// Un alias candidato: `exact` es falso si usa un sustituto (otro fonema o un grupo reducido).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Alias.
    pub alias: String,
    /// Sin sustituciones.
    pub exact: bool,
}

/// Candidatos de una unidad: `lead` es el VC que va antes del CV (solo `es-vccv`, tras vocal);
/// `main` es el fragmento de la unidad.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnitCandidates {
    /// VC previo (puede estar vacío).
    pub lead: Vec<Candidate>,
    /// Fragmento principal.
    pub main: Vec<Candidate>,
}

/// Símbolos de un fonema en un esquema, en orden de preferencia, con su exactitud.
fn symbols(phone: Phone, scheme: AliasScheme) -> &'static [(&'static str, bool)] {
    use Phone as P;
    let es = matches!(scheme, AliasScheme::EsVccv);
    match phone {
        P::P => &[("p", true)],
        P::T => &[("t", true)],
        P::K => &[("k", true)],
        P::BetaA if es => &[("B", true), ("b", false)],
        P::DeltaA if es => &[("D", true), ("d", false)],
        P::GammaA if es => &[("G", true), ("g", false)],
        P::B | P::BetaA => &[("b", true)],
        P::D | P::DeltaA => &[("d", true)],
        P::G | P::GammaA => &[("g", true)],
        P::F => &[("f", true), ("h", false)],
        P::S => &[("s", true)],
        P::X if es => &[("x", true), ("h", false)],
        P::X => &[("h", false)],
        P::Sh => &[("sh", true), ("ch", false)],
        P::Zh if es => &[("jj", true), ("y", false)],
        P::Zh => &[("ll", false), ("y", false)],
        P::Yod if es => &[("y", true), ("jj", false)],
        P::Yod => &[("y", true), ("ll", false)],
        P::Ch => &[("ch", true)],
        P::M => &[("m", true)],
        P::N | P::Ng => &[("n", true)],
        P::Ny if es => &[("nJ", true), ("ny", false)],
        P::Ny => &[("ny", true), ("ni", true)],
        P::L => &[("l", true), ("r", false)],
        P::Tap => &[("r", true)],
        P::Trill => &[("rr", true), ("r", false)],
        P::Yeismo => &[("y", false)],
        // Vocales y semivocales no forman parte de los grupos.
        _ => &[],
    }
}

/// Combinaciones de símbolos de un grupo: `(texto, primer símbolo, exacto)`, primero las exactas.
fn spellings(cluster: &[Phone], scheme: AliasScheme) -> Vec<(String, String, bool)> {
    let mut out: Vec<(String, String, bool)> = vec![(String::new(), String::new(), true)];
    for (i, phone) in cluster.iter().enumerate() {
        let options = symbols(*phone, scheme);
        let mut next = Vec::with_capacity(out.len() * options.len().max(1));
        for (text, first, exact) in &out {
            for (sym, sym_exact) in options {
                let first = if i == 0 {
                    (*sym).to_owned()
                } else {
                    first.clone()
                };
                next.push((format!("{text}{sym}"), first, *exact && *sym_exact));
            }
        }
        out = next;
    }
    out.sort_by_key(|(_, _, exact)| !*exact);
    out
}

fn push(list: &mut Vec<Candidate>, alias: String, exact: bool) {
    if !list.iter().any(|c| c.alias == alias) {
        list.push(Candidate { alias, exact });
    }
}

/// Candidatos de una unidad en un esquema, en orden de preferencia.
#[allow(clippy::too_many_lines)] // una rama por tipo de unidad, lineal
pub fn candidates(scheme: AliasScheme, key: UnitKey) -> UnitCandidates {
    let mut out = UnitCandidates::default();
    match key {
        UnitKey::Onset {
            prev,
            cluster,
            vowel,
        } => {
            let phones = ONSET_CLUSTERS
                .get(usize::from(cluster))
                .copied()
                .unwrap_or(&[]);
            let mut groups: Vec<(&[Phone], bool)> = vec![(phones, true)];
            if phones.len() > 1
                && let Some(last) = phones.last()
            {
                // Grupo sin fragmento propio: se canta su última consonante.
                groups.push((std::slice::from_ref(last), false));
            }
            for (group, group_exact) in groups {
                for (c, first, exact) in spellings(group, scheme) {
                    onset(
                        &mut out,
                        scheme,
                        prev,
                        &c,
                        &first,
                        vowel,
                        exact && group_exact,
                    );
                }
            }
        }
        UnitKey::Coda { vowel, cluster } => {
            let phones = CODA_CLUSTERS
                .get(usize::from(cluster))
                .copied()
                .unwrap_or(&[]);
            let v = vowel.letter();
            for (cc, first, exact) in spellings(phones, scheme) {
                if cc.is_empty() {
                    continue;
                }
                match scheme {
                    AliasScheme::EsVccv => {
                        push(&mut out.main, format!("{v} {cc}"), exact);
                        push(&mut out.main, format!("{v}{cc}"), exact);
                        let partial = exact && phones.len() == 1;
                        push(&mut out.main, format!("{v} {first}"), partial);
                        push(&mut out.main, format!("{v}{first}"), partial);
                    }
                    AliasScheme::JaVcv => {
                        push(
                            &mut out.main,
                            format!("{v} {first}"),
                            exact && phones.len() == 1,
                        );
                    }
                    AliasScheme::Cv => {}
                }
            }
        }
        UnitKey::Ending { vowel } => {
            let v = vowel.letter();
            let forms: &[&str] = match scheme {
                AliasScheme::EsVccv => &["{v}-", "{v} -", "{v} R"],
                AliasScheme::JaVcv => &["{v} R", "{v} -", "{v}-"],
                AliasScheme::Cv => &[],
            };
            for form in forms {
                push(&mut out.main, form.replace("{v}", v), true);
            }
        }
    }
    out
}

fn onset(
    out: &mut UnitCandidates,
    scheme: AliasScheme,
    prev: Prev,
    c: &str,
    first: &str,
    vowel: Vowel,
    exact: bool,
) {
    let v = vowel.letter();
    let base = format!("{c}{v}");
    let k = kana(&base);
    match scheme {
        AliasScheme::EsVccv => match prev {
            Prev::Silence => {
                push(&mut out.main, format!("-{base}"), exact);
                push(&mut out.main, format!("- {base}"), exact);
                push(&mut out.main, base, exact);
            }
            Prev::Vowel(p) if c.is_empty() => {
                let p = p.letter();
                push(&mut out.main, format!("{p} {v}"), exact);
                push(&mut out.main, format!("{p}{v}"), exact);
                push(&mut out.main, format!("- {v}"), false);
            }
            Prev::Vowel(p) => {
                let p = p.letter();
                push(&mut out.lead, format!("{p} {first}"), exact);
                push(&mut out.lead, format!("{p}{first}"), exact);
                push(&mut out.main, base.clone(), exact);
                push(&mut out.main, format!("_{base}"), exact);
                push(&mut out.main, format!("-{base}"), exact);
            }
            Prev::N => {
                push(&mut out.main, base.clone(), exact);
                push(&mut out.main, format!("-{base}"), exact);
                push(&mut out.main, format!("- {base}"), exact);
            }
        },
        AliasScheme::JaVcv => {
            let before = match prev {
                Prev::Vowel(p) => Some(p.letter()),
                Prev::N => Some("n"),
                Prev::Silence => None,
            };
            if let Some(p) = before {
                push(&mut out.main, format!("{p} {base}"), exact);
            }
            push(&mut out.main, format!("- {base}"), exact);
            push(&mut out.main, format!("{base}2"), exact);
            push(&mut out.main, base.clone(), exact);
            if let Some(k) = k {
                if let Some(p) = before {
                    push(&mut out.main, format!("{p} {k}"), exact);
                }
                push(&mut out.main, format!("- {k}"), exact);
                push(&mut out.main, k.to_owned(), exact);
            }
        }
        AliasScheme::Cv => {
            push(&mut out.main, format!("- {base}"), exact);
            push(&mut out.main, base, exact);
            if let Some(k) = k {
                push(&mut out.main, format!("- {k}"), exact);
                push(&mut out.main, k.to_owned(), exact);
            }
        }
    }
}

/// Esquema de un banco por sus alias (contracts/alias-maps.md, «Detección automática»).
pub fn detect_scheme<'a>(aliases: impl IntoIterator<Item = &'a str>) -> AliasScheme {
    let (mut dash_cv, mut vowel_cv) = (0usize, 0usize);
    for alias in aliases {
        let mut chars = alias.chars();
        let first = chars.next();
        let second = chars.next();
        if first == Some('-') && second.is_some_and(|c| c.is_ascii_alphabetic()) {
            dash_cv += 1;
        }
        if let Some((p, rest)) = alias.split_once(' ')
            && matches!(p, "a" | "e" | "i" | "o" | "u")
            && rest.len() >= 2
            && rest.ends_with(['a', 'e', 'i', 'o', 'u'])
        {
            vowel_cv += 1;
        }
    }
    if dash_cv >= 20 && dash_cv >= vowel_cv {
        AliasScheme::EsVccv
    } else if vowel_cv >= 20 {
        AliasScheme::JaVcv
    } else {
        AliasScheme::Cv
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::singer::bank::units::{coda_index, onset_index};
    use Phone as P;

    fn main(scheme: AliasScheme, key: UnitKey) -> Vec<String> {
        candidates(scheme, key)
            .main
            .into_iter()
            .map(|c| c.alias)
            .collect()
    }

    #[test]
    fn es_vccv_follows_openutau() {
        let ka = UnitKey::Onset {
            prev: Prev::Silence,
            cluster: onset_index(&[P::K]),
            vowel: Vowel::A,
        };
        assert_eq!(main(AliasScheme::EsVccv, ka)[0], "-ka");
        let asa = UnitKey::Onset {
            prev: Prev::Vowel(Vowel::A),
            cluster: onset_index(&[P::S]),
            vowel: Vowel::A,
        };
        let c = candidates(AliasScheme::EsVccv, asa);
        assert_eq!(c.lead[0].alias, "a s");
        assert_eq!(c.main[0].alias, "sa");
        let tra = UnitKey::Onset {
            prev: Prev::Silence,
            cluster: onset_index(&[P::T, P::Tap]),
            vowel: Vowel::A,
        };
        assert_eq!(main(AliasScheme::EsVccv, tra)[0], "-tra");
        let coda = UnitKey::Coda {
            vowel: Vowel::A,
            cluster: coda_index(&[P::N, P::S]),
        };
        assert_eq!(main(AliasScheme::EsVccv, coda)[0], "a ns");
        assert_eq!(
            main(AliasScheme::EsVccv, UnitKey::Ending { vowel: Vowel::O })[0],
            "o-"
        );
    }

    #[test]
    fn ja_vcv_uses_vcv_then_kana_and_substitutes_l() {
        let una = UnitKey::Onset {
            prev: Prev::Vowel(Vowel::U),
            cluster: onset_index(&[P::N]),
            vowel: Vowel::A,
        };
        let m = main(AliasScheme::JaVcv, una);
        assert_eq!(m[0], "u na");
        assert!(m.contains(&"- な".to_owned()));
        let lu = candidates(
            AliasScheme::JaVcv,
            UnitKey::Onset {
                prev: Prev::Silence,
                cluster: onset_index(&[P::L]),
                vowel: Vowel::U,
            },
        );
        let ru = lu.main.iter().find(|c| c.alias == "- る").unwrap();
        assert!(!ru.exact, "la «l» cantada como «r» es un sustituto");
        assert_eq!(lu.main[0].alias, "- lu");
        let tra2 = main(
            AliasScheme::JaVcv,
            UnitKey::Onset {
                prev: Prev::Silence,
                cluster: onset_index(&[P::T, P::Tap]),
                vowel: Vowel::A,
            },
        );
        assert!(tra2.contains(&"tra2".to_owned()));
        let ns = main(
            AliasScheme::JaVcv,
            UnitKey::Coda {
                vowel: Vowel::E,
                cluster: coda_index(&[P::S]),
            },
        );
        assert_eq!(ns, ["e s"]);
    }

    #[test]
    fn exact_candidates_come_first() {
        for scheme in [AliasScheme::EsVccv, AliasScheme::JaVcv, AliasScheme::Cv] {
            for cluster in 0..ONSET_CLUSTERS.len() {
                let key = UnitKey::Onset {
                    prev: Prev::Silence,
                    cluster: u8::try_from(cluster).unwrap(),
                    vowel: Vowel::E,
                };
                let m = candidates(scheme, key).main;
                assert!(!m.is_empty(), "{scheme:?} {cluster}");
                let first_inexact = m.iter().position(|c| !c.exact).unwrap_or(m.len());
                assert!(
                    m[first_inexact..].iter().all(|c| !c.exact) || scheme == AliasScheme::JaVcv,
                    "{scheme:?} {cluster}: {m:?}"
                );
            }
        }
    }

    #[test]
    fn detects_schemes() {
        let vccv: Vec<String> = ["ka", "ke", "ki", "ko", "ku", "sa", "se", "si", "so", "su"]
            .iter()
            .flat_map(|s| [format!("-{s}"), (*s).to_owned()])
            .chain(["a k".to_owned()])
            .collect();
        let vccv = vccv.iter().map(String::as_str).chain(["-ta"; 15]);
        assert_eq!(detect_scheme(vccv), AliasScheme::EsVccv);
        let ja = ["a ka", "a sa", "e ta", "o na", "u ma"].repeat(5);
        assert_eq!(detect_scheme(ja), AliasScheme::JaVcv);
        assert_eq!(detect_scheme(["ka", "sa"]), AliasScheme::Cv);
        assert_eq!(AliasScheme::from_key("ja-vcv"), Some(AliasScheme::JaVcv));
    }
}
