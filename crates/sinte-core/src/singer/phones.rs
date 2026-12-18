//! Fonemas del español que canta Sinte Voz (data-model, «Fonemas») y sus objetivos acústicos.
//!
//! Las vocales usan los formantes de research R5 (Aronson y Furmanski, 2000, hombres). Los
//! objetivos de las consonantes son valores iniciales adaptados de Klatt (1980): se ajustan de
//! oído con la prueba de escucha (SC-2204).

use crate::constants::FORMANT_COUNT;

/// Dialecto (DIALECT): decide cómo suenan *ll* e *y* consonántica (yeísmo).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Dialect {
    /// Seseo y yeísmo con [ʝ].
    Neutro,
    /// Seseo y yeísmo con [ʒ] sonora (valor por defecto, clarificación de 2026-12-17).
    #[default]
    Rioplatense,
}

impl Dialect {
    /// Todos los dialectos en orden de índice.
    pub const ALL: [Self; 2] = [Self::Neutro, Self::Rioplatense];

    /// Índice estable.
    pub const fn index(self) -> u8 {
        match self {
            Self::Neutro => 0,
            Self::Rioplatense => 1,
        }
    }

    /// Dialecto a partir de su índice.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// Etiqueta para el panel.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Neutro => "NEUTRO",
            Self::Rioplatense => "RIOPLATENSE",
        }
    }

    /// Clave estable en los archivos (`"neutro"`, `"rioplatense"`).
    pub const fn key(self) -> &'static str {
        match self {
            Self::Neutro => "neutro",
            Self::Rioplatense => "rioplatense",
        }
    }

    /// Dialecto a partir de su clave (sin distinguir mayúsculas).
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|d| d.key().eq_ignore_ascii_case(key.trim()))
    }
}

/// Clase articulatoria de un fonema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PhoneClass {
    /// Vocal.
    Vowel,
    /// Semivocal /j w/.
    Glide,
    /// Oclusiva.
    Stop,
    /// Aproximante [β ð ɣ].
    Approximant,
    /// Fricativa.
    Fricative,
    /// Africada /tʃ/.
    Affricate,
    /// Nasal.
    Nasal,
    /// Lateral /l/.
    Lateral,
    /// Vibrante simple /ɾ/.
    Tap,
    /// Vibrante múltiple /r/.
    Trill,
}

impl PhoneClass {
    /// `true` para vocales y semivocales (las que forman el núcleo de la sílaba).
    pub const fn is_vocalic(self) -> bool {
        matches!(self, Self::Vowel | Self::Glide)
    }
}

/// Fonema. El índice (`as u8`) es estable: los nuevos se añaden al final.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Phone {
    /// /a/
    A,
    /// /e/
    E,
    /// /i/
    I,
    /// /o/
    O,
    /// /u/
    U,
    /// Semivocal /j/.
    J,
    /// Semivocal /w/.
    W,
    /// /p/
    P,
    /// /t/
    T,
    /// /k/
    K,
    /// /b/ oclusiva.
    B,
    /// /d/ oclusiva.
    D,
    /// /g/ oclusiva.
    G,
    /// [β]
    BetaA,
    /// [ð]
    DeltaA,
    /// [ɣ]
    GammaA,
    /// /f/
    F,
    /// /s/
    S,
    /// /x/
    X,
    /// [ʃ] (fricación de la /tʃ/).
    Sh,
    /// [ʒ] (yeísmo rioplatense).
    Zh,
    /// [ʝ] (yeísmo neutro).
    Yod,
    /// *ll* / *y* consonántica: se realiza según DIALECT al cantar (research R6).
    Yeismo,
    /// /tʃ/
    Ch,
    /// /m/
    M,
    /// /n/
    N,
    /// /ɲ/
    Ny,
    /// [ŋ]
    Ng,
    /// /l/
    L,
    /// /ɾ/
    Tap,
    /// /r/
    Trill,
}

/// Fonemas en total.
pub const PHONE_COUNT: usize = 31;

impl Phone {
    /// Todos los fonemas en orden de índice.
    pub const ALL: [Self; PHONE_COUNT] = [
        Self::A,
        Self::E,
        Self::I,
        Self::O,
        Self::U,
        Self::J,
        Self::W,
        Self::P,
        Self::T,
        Self::K,
        Self::B,
        Self::D,
        Self::G,
        Self::BetaA,
        Self::DeltaA,
        Self::GammaA,
        Self::F,
        Self::S,
        Self::X,
        Self::Sh,
        Self::Zh,
        Self::Yod,
        Self::Yeismo,
        Self::Ch,
        Self::M,
        Self::N,
        Self::Ny,
        Self::Ng,
        Self::L,
        Self::Tap,
        Self::Trill,
    ];

    /// Índice estable.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Clase articulatoria.
    pub const fn class(self) -> PhoneClass {
        match self {
            Self::A | Self::E | Self::I | Self::O | Self::U => PhoneClass::Vowel,
            Self::J | Self::W => PhoneClass::Glide,
            Self::P | Self::T | Self::K | Self::B | Self::D | Self::G => PhoneClass::Stop,
            Self::BetaA | Self::DeltaA | Self::GammaA => PhoneClass::Approximant,
            Self::F | Self::S | Self::X | Self::Sh | Self::Zh | Self::Yod | Self::Yeismo => {
                PhoneClass::Fricative
            }
            Self::Ch => PhoneClass::Affricate,
            Self::M | Self::N | Self::Ny | Self::Ng => PhoneClass::Nasal,
            Self::L => PhoneClass::Lateral,
            Self::Tap => PhoneClass::Tap,
            Self::Trill => PhoneClass::Trill,
        }
    }

    /// `true` si es vocal.
    pub const fn is_vowel(self) -> bool {
        matches!(self.class(), PhoneClass::Vowel)
    }

    /// `true` si es nasal.
    pub const fn is_nasal(self) -> bool {
        matches!(self.class(), PhoneClass::Nasal)
    }

    /// El fonema que suena en `dialect`: resuelve el yeísmo; los demás quedan igual.
    #[must_use]
    pub const fn realized(self, dialect: Dialect) -> Self {
        match (self, dialect) {
            (Self::Yeismo, Dialect::Neutro) => Self::Yod,
            (Self::Yeismo, Dialect::Rioplatense) => Self::Zh,
            (other, _) => other,
        }
    }

    /// Símbolo IPA en `dialect` (contracts/lyric-syntax.md).
    pub const fn ipa(self, dialect: Dialect) -> &'static str {
        match self.realized(dialect) {
            Self::A => "a",
            Self::E => "e",
            Self::I => "i",
            Self::O => "o",
            Self::U => "u",
            Self::J => "j",
            Self::W => "w",
            Self::P => "p",
            Self::T => "t",
            Self::K => "k",
            Self::B => "b",
            Self::D => "d",
            Self::G => "g",
            Self::BetaA => "β",
            Self::DeltaA => "ð",
            Self::GammaA => "ɣ",
            Self::F => "f",
            Self::S => "s",
            Self::X => "x",
            Self::Sh => "ʃ",
            Self::Zh => "ʒ",
            Self::Yod | Self::Yeismo => "ʝ",
            Self::Ch => "tʃ",
            Self::M => "m",
            Self::N => "n",
            Self::Ny => "ɲ",
            Self::Ng => "ŋ",
            Self::L => "l",
            Self::Tap => "ɾ",
            Self::Trill => "r",
        }
    }

    /// Duración nominal en milisegundos (data-model). Las vocales duran lo que la nota: 0.
    pub const fn nominal_ms(self) -> f32 {
        match self {
            Self::A | Self::E | Self::I | Self::O | Self::U => 0.0,
            Self::J | Self::W => crate::constants::GLIDE_MS,
            Self::BetaA | Self::DeltaA | Self::GammaA => 50.0,
            Self::T | Self::B | Self::D | Self::G => 55.0,
            Self::F | Self::S | Self::Sh => 100.0,
            Self::X | Self::Zh => 90.0,
            Self::P | Self::Yod | Self::Yeismo | Self::Ng => 60.0,
            Self::L | Self::M | Self::N => 70.0,
            Self::K => 75.0,
            Self::Ch | Self::Trill => 110.0,
            Self::Ny => 80.0,
            Self::Tap => crate::constants::TAP_MS,
        }
    }

    /// Duración de la oclusión de una oclusiva o africada, en milisegundos (el resto es la
    /// explosión o la fricación). 0 para las demás.
    pub const fn closure_ms(self) -> f32 {
        match self {
            Self::P | Self::K | Self::Ch | Self::B | Self::D | Self::G => 45.0,
            Self::T => 40.0,
            _ => 0.0,
        }
    }
}

/// Parte de un fonema que suena en un momento (las oclusivas y vibrantes tienen varias).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum PhonePart {
    /// Parte estable (vocales, fricativas, nasales…, y la vocal neutra entre golpes de /r/).
    #[default]
    Steady,
    /// Oclusión: silencio (o murmullo sonoro) de una oclusiva, o golpe de una vibrante.
    Closure,
    /// Explosión de una oclusiva o fricación de una africada.
    Release,
}

/// Objetivo acústico de un fonema para el motor de formantes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormantTarget {
    /// Frecuencias de F1–F5, en Hz.
    pub formants: [f32; FORMANT_COUNT],
    /// Anchos de banda B1–B5, en Hz.
    pub bandwidths: [f32; FORMANT_COUNT],
    /// Amplitud de la rama sonora (0..1).
    pub voicing: f32,
    /// Amplitud de la rama de ruido (0..1).
    pub frication: f32,
    /// Centros de las dos resonancias de la fricación, en Hz.
    pub fric_hz: [f32; 2],
    /// Anchos de banda de las resonancias de la fricación, en Hz.
    pub fric_bw: [f32; 2],
    /// Parte de ruido sin filtrar por las resonancias (paso alto), 0..1.
    pub fric_hp: f32,
    /// Antiformante (cero) de las nasales y de /l/: frecuencia en Hz.
    pub zero_hz: f32,
    /// Ancho de banda del antiformante, en Hz.
    pub zero_bw: f32,
    /// Profundidad del antiformante (0 = ninguno, 1 = muesca completa).
    pub zero_depth: f32,
}

/// F4 de todos los fonemas, en Hz (Klatt, 1980).
const F4_HZ: f32 = 3300.0;
/// F5 de todos los fonemas, en Hz (Klatt, 1980).
const F5_HZ: f32 = 3750.0;
/// Anchos de banda de las vocales (Klatt, 1980).
const VOWEL_BW: [f32; FORMANT_COUNT] = [60.0, 90.0, 150.0, 200.0, 200.0];
/// Anchos de banda de las nasales: F1 marcado y F2–F3 presentes pero amortiguados, para que el
/// murmullo no suene como la barra sonora de /b d g/.
const NASAL_BW: [f32; FORMANT_COUNT] = [80.0, 150.0, 250.0, 300.0, 300.0];
/// Anchos de banda de la lateral /l/: F2 y F3 más anchos que en las vocales.
const LATERAL_BW: [f32; FORMANT_COUNT] = [70.0, 150.0, 300.0, 300.0, 300.0];
/// Amplitud de las semivocales (−3 dB).
const GLIDE_LEVEL: f32 = 0.708;
/// Amplitud de las aproximantes (−10 dB).
const APPROXIMANT_LEVEL: f32 = 0.316;
/// Amplitud de las nasales (−5 dB): el murmullo tiene que oírse como un sonido sostenido.
const NASAL_LEVEL: f32 = 0.56;
/// Amplitud del murmullo sonoro de las oclusivas sonoras (−20 dB): bien por debajo de las nasales.
const VOICE_BAR_LEVEL: f32 = 0.1;

/// F1–F3 de /a/ (research R5).
pub const VOWEL_A: [f32; 3] = [830.0, 1350.0, 2450.0];
/// F1–F3 de /e/ (research R5).
pub const VOWEL_E: [f32; 3] = [430.0, 2120.0, 2628.0];
/// F1–F3 de /i/ (research R5).
pub const VOWEL_I: [f32; 3] = [290.0, 2295.0, 2915.0];
/// F1–F3 de /o/ (research R5).
pub const VOWEL_O: [f32; 3] = [510.0, 860.0, 2480.0];
/// F1–F3 de /u/ (research R5).
pub const VOWEL_U: [f32; 3] = [335.0, 720.0, 2380.0];

const fn formants(f: [f32; 3]) -> [f32; FORMANT_COUNT] {
    [f[0], f[1], f[2], F4_HZ, F5_HZ]
}

const fn voiced(f: [f32; 3], bw: [f32; FORMANT_COUNT], level: f32) -> FormantTarget {
    FormantTarget {
        formants: formants(f),
        bandwidths: bw,
        voicing: level,
        frication: 0.0,
        fric_hz: [3000.0, 5000.0],
        fric_bw: [1000.0, 2000.0],
        fric_hp: 0.0,
        zero_hz: 1500.0,
        zero_bw: 200.0,
        zero_depth: 0.0,
    }
}

const fn noise(f: [f32; 3], level: f32, hz: [f32; 2], bw: [f32; 2], hp: f32) -> FormantTarget {
    FormantTarget {
        formants: formants(f),
        bandwidths: VOWEL_BW,
        voicing: 0.0,
        frication: level,
        fric_hz: hz,
        fric_bw: bw,
        fric_hp: hp,
        zero_hz: 1500.0,
        zero_bw: 200.0,
        zero_depth: 0.0,
    }
}

const fn with_voicing(t: FormantTarget, voicing: f32) -> FormantTarget {
    FormantTarget { voicing, ..t }
}

/// Agrega un antiformante (cero) a `t`.
const fn with_zero(t: FormantTarget, hz: f32, bw: f32, depth: f32) -> FormantTarget {
    FormantTarget {
        zero_hz: hz,
        zero_bw: bw,
        zero_depth: depth,
        ..t
    }
}

const fn silent(f: [f32; 3]) -> FormantTarget {
    voiced(f, VOWEL_BW, 0.0)
}

/// Locus (F1–F3) de las consonantes labiales, dentales, velares y palatales. El velar junta
/// F2 y F3 («pinza velar»), lo que lo separa del dental.
const LABIAL: [f32; 3] = [250.0, 800.0, 2100.0];
const DENTAL: [f32; 3] = [250.0, 1700.0, 2700.0];
const VELAR: [f32; 3] = [250.0, 2000.0, 2250.0];
const PALATAL: [f32; 3] = [300.0, 2100.0, 2800.0];
const PALATAL_FRIC_HZ: [f32; 2] = [2800.0, 4500.0];
const PALATAL_FRIC_BW: [f32; 2] = [1000.0, 2000.0];

/// Explosión de una oclusiva: ruido breve con el color del lugar de articulación.
const fn burst(locus: [f32; 3], level: f32, hz: [f32; 2], bw: [f32; 2], hp: f32) -> FormantTarget {
    noise(locus, level, hz, bw, hp)
}

/// Explosión labial /p b/: difusa y grave.
const BURST_LABIAL: ([f32; 2], [f32; 2], f32) = ([700.0, 1500.0], [900.0, 1500.0], 0.0);
/// Explosión dental /t d/: difusa y aguda.
const BURST_DENTAL: ([f32; 2], [f32; 2], f32) = ([3800.0, 5500.0], [1500.0, 2500.0], 0.3);
/// Explosión velar /k g/: compacta, en la zona de F2–F3.
const BURST_VELAR: ([f32; 2], [f32; 2], f32) = ([2300.0, 3100.0], [850.0, 1350.0], 0.0);

/// Objetivo de las oclusivas (oclusión y explosión) y de la oclusión de /tʃ/.
const fn stop_target(phone: Phone, part: PhonePart) -> FormantTarget {
    use Phone as P;
    use PhonePart as Part;
    match (phone, part) {
        (P::P, Part::Closure) => silent(LABIAL),
        (P::T, Part::Closure) => silent(DENTAL),
        (P::K, Part::Closure) => silent(VELAR),
        (P::B, Part::Closure) => voiced([200.0, 800.0, 2100.0], NASAL_BW, VOICE_BAR_LEVEL),
        (P::D, Part::Closure) => voiced([200.0, 1700.0, 2700.0], NASAL_BW, VOICE_BAR_LEVEL),
        (P::G, Part::Closure) => voiced([200.0, 2000.0, 2250.0], NASAL_BW, VOICE_BAR_LEVEL),
        (P::P, _) => burst(LABIAL, 0.55, BURST_LABIAL.0, BURST_LABIAL.1, BURST_LABIAL.2),
        (P::T, _) => burst(DENTAL, 0.5, BURST_DENTAL.0, BURST_DENTAL.1, BURST_DENTAL.2),
        (P::K, _) => burst(VELAR, 1.0, BURST_VELAR.0, BURST_VELAR.1, BURST_VELAR.2),
        (P::B, _) => with_voicing(
            burst(LABIAL, 0.25, BURST_LABIAL.0, BURST_LABIAL.1, BURST_LABIAL.2),
            0.5,
        ),
        (P::D, _) => with_voicing(
            burst(DENTAL, 0.3, BURST_DENTAL.0, BURST_DENTAL.1, BURST_DENTAL.2),
            0.5,
        ),
        (P::G, _) => with_voicing(
            burst(VELAR, 0.5, BURST_VELAR.0, BURST_VELAR.1, BURST_VELAR.2),
            0.5,
        ),
        // Oclusión de /tʃ/ (la única otra que llega aquí).
        _ => silent(PALATAL),
    }
}

/// Nasales y /l/: murmullo con su antiformante (cero), que apaga una banda según el lugar.
const fn sonorant_target(phone: Phone) -> FormantTarget {
    use Phone as P;
    match phone {
        P::M => with_zero(
            voiced([250.0, 1000.0, 2200.0], NASAL_BW, NASAL_LEVEL),
            1100.0,
            250.0,
            0.9,
        ),
        P::N => with_zero(
            voiced([250.0, 1500.0, 2600.0], NASAL_BW, NASAL_LEVEL),
            1900.0,
            300.0,
            0.9,
        ),
        P::Ny => with_zero(
            voiced([250.0, 2000.0, 2800.0], NASAL_BW, NASAL_LEVEL),
            2600.0,
            350.0,
            0.9,
        ),
        P::Ng => with_zero(
            voiced([250.0, 2000.0, 2250.0], NASAL_BW, NASAL_LEVEL),
            3000.0,
            400.0,
            0.9,
        ),
        // /l/ (la única otra que llega aquí).
        _ => with_zero(
            voiced([360.0, 1600.0, 2800.0], LATERAL_BW, 0.7),
            2200.0,
            300.0,
            0.7,
        ),
    }
}

/// Objetivo acústico de `phone` (ya realizado según el dialecto) en su parte `part`.
pub const fn formant_target(phone: Phone, part: PhonePart) -> FormantTarget {
    use Phone as P;
    use PhonePart as Part;
    match (phone, part) {
        (P::A, _) => voiced(VOWEL_A, VOWEL_BW, 1.0),
        (P::E, _) => voiced(VOWEL_E, VOWEL_BW, 1.0),
        (P::I, _) => voiced(VOWEL_I, VOWEL_BW, 1.0),
        (P::O, _) => voiced(VOWEL_O, VOWEL_BW, 1.0),
        (P::U, _) => voiced(VOWEL_U, VOWEL_BW, 1.0),
        (P::J, _) => voiced(VOWEL_I, VOWEL_BW, GLIDE_LEVEL),
        (P::W, _) => voiced(VOWEL_U, VOWEL_BW, GLIDE_LEVEL),
        (P::P | P::T | P::K | P::B | P::D | P::G, _) | (P::Ch, Part::Closure) => {
            stop_target(phone, part)
        }
        (P::BetaA, _) => voiced([300.0, 900.0, 2100.0], VOWEL_BW, APPROXIMANT_LEVEL),
        (P::DeltaA, _) => voiced([300.0, 1400.0, 2600.0], VOWEL_BW, APPROXIMANT_LEVEL),
        (P::GammaA, _) => voiced([300.0, 1300.0, 2300.0], VOWEL_BW, APPROXIMANT_LEVEL),
        (P::F, _) => noise(LABIAL, 0.08, [2500.0, 7000.0], [3000.0, 4000.0], 0.8),
        (P::S, _) => noise(DENTAL, 0.6, [5000.0, 7500.0], [1500.0, 3000.0], 0.3),
        (P::X, _) => noise(VELAR, 0.7, [1500.0, 2800.0], [500.0, 900.0], 0.0),
        (P::Sh | P::Ch, _) => noise(
            [300.0, 1900.0, 2700.0],
            0.6,
            PALATAL_FRIC_HZ,
            PALATAL_FRIC_BW,
            0.0,
        ),
        (P::Zh, _) => with_voicing(
            noise(
                [300.0, 1900.0, 2700.0],
                0.3,
                PALATAL_FRIC_HZ,
                PALATAL_FRIC_BW,
                0.0,
            ),
            0.5,
        ),
        (P::Yod | P::Yeismo, _) => FormantTarget {
            frication: 0.1,
            fric_hz: [3000.0, 4500.0],
            fric_bw: [1500.0, 2000.0],
            ..voiced([300.0, 2200.0, 2900.0], VOWEL_BW, 0.7)
        },
        (P::M | P::N | P::Ny | P::Ng | P::L, _) => sonorant_target(phone),
        (P::Tap | P::Trill, Part::Closure) => voiced([350.0, 1500.0, 2400.0], VOWEL_BW, 0.3),
        (P::Tap | P::Trill, _) => voiced([450.0, 1400.0, 2300.0], VOWEL_BW, 0.75),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn indices_are_stable_and_unique() {
        assert_eq!(Phone::ALL.len(), PHONE_COUNT);
        for (i, phone) in Phone::ALL.iter().enumerate() {
            assert_eq!(phone.index(), i);
        }
        assert_eq!(Phone::Trill.index(), 30);
    }

    #[test]
    fn ipa_symbols_are_unique_except_yeismo() {
        let symbols: HashSet<&str> = Phone::ALL
            .iter()
            .filter(|p| **p != Phone::Yeismo)
            .map(|p| p.ipa(Dialect::Neutro))
            .collect();
        assert_eq!(symbols.len(), PHONE_COUNT - 1);
    }

    #[test]
    fn yeismo_depends_on_the_dialect() {
        assert_eq!(Phone::Yeismo.ipa(Dialect::Neutro), "ʝ");
        assert_eq!(Phone::Yeismo.ipa(Dialect::Rioplatense), "ʒ");
        assert_eq!(Phone::Yeismo.realized(Dialect::Rioplatense), Phone::Zh);
        assert_eq!(Phone::S.realized(Dialect::Rioplatense), Phone::S);
        assert_eq!(Dialect::default(), Dialect::Rioplatense);
    }

    #[test]
    fn classes_match_the_data_model() {
        assert_eq!(Phone::A.class(), PhoneClass::Vowel);
        assert_eq!(Phone::W.class(), PhoneClass::Glide);
        assert_eq!(Phone::G.class(), PhoneClass::Stop);
        assert_eq!(Phone::DeltaA.class(), PhoneClass::Approximant);
        assert_eq!(Phone::Zh.class(), PhoneClass::Fricative);
        assert_eq!(Phone::Ch.class(), PhoneClass::Affricate);
        assert_eq!(Phone::Ng.class(), PhoneClass::Nasal);
        assert_eq!(Phone::Trill.class(), PhoneClass::Trill);
    }

    #[test]
    fn vowels_use_the_research_table() {
        let expected = [
            (Phone::I, [290.0, 2295.0, 2915.0]),
            (Phone::E, [430.0, 2120.0, 2628.0]),
            (Phone::A, [830.0, 1350.0, 2450.0]),
            (Phone::O, [510.0, 860.0, 2480.0]),
            (Phone::U, [335.0, 720.0, 2380.0]),
        ];
        for (phone, f) in expected {
            let t = formant_target(phone, PhonePart::Steady);
            let close = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01);
            assert!(
                close(&t.formants, &[f[0], f[1], f[2], 3300.0, 3750.0]),
                "{phone:?}"
            );
            assert!(close(&t.bandwidths, &[60.0, 90.0, 150.0, 200.0, 200.0]));
            assert!((t.voicing - 1.0).abs() < f32::EPSILON);
            assert!(t.frication.abs() < f32::EPSILON);
        }
    }

    #[test]
    fn every_target_is_sane() {
        for phone in Phone::ALL {
            for part in [PhonePart::Steady, PhonePart::Closure, PhonePart::Release] {
                let t = formant_target(phone, part);
                assert!(t.voicing >= 0.0 && t.voicing <= 1.0);
                assert!(t.frication >= 0.0 && t.frication <= 1.0);
                for w in t.formants.windows(2) {
                    assert!(w[0] < w[1], "{phone:?} {part:?}");
                }
                assert!(t.bandwidths.iter().all(|b| *b > 0.0));
            }
        }
    }

    #[test]
    fn dialect_keys_round_trip() {
        for d in Dialect::ALL {
            assert_eq!(Dialect::from_key(d.key()), Some(d));
            assert_eq!(Dialect::from_index(d.index()), Some(d));
        }
        assert_eq!(Dialect::from_key("RIOPLATENSE"), Some(Dialect::Rioplatense));
    }
}
