//! Parámetros de la caja de ritmos (spec 009, data-model «Parámetros»).
//!
//! El orden de [`DrumParamId::ALL`] es el identificador estable (estado del plugin y presets):
//! los parámetros nuevos se añaden al final.

use super::track::Track;
use crate::params::{ParamKind, ParamSpecOf, ParamTable, Taper, Unit};

/// Identificador estable de un parámetro de la caja de ritmos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrumParamId {
    /// Nivel de la pista KICK.
    KickLevel,
    /// Panorama de la pista KICK.
    KickPan,
    /// Silencio de la pista KICK.
    KickMute,
    /// Solo de la pista KICK.
    KickSolo,
    /// Nivel de la pista SNARE.
    SnareLevel,
    /// Panorama de la pista SNARE.
    SnarePan,
    /// Silencio de la pista SNARE.
    SnareMute,
    /// Solo de la pista SNARE.
    SnareSolo,
    /// Nivel de la pista CLAP.
    ClapLevel,
    /// Panorama de la pista CLAP.
    ClapPan,
    /// Silencio de la pista CLAP.
    ClapMute,
    /// Solo de la pista CLAP.
    ClapSolo,
    /// Nivel de la pista CL HAT.
    ClosedHatLevel,
    /// Panorama de la pista CL HAT.
    ClosedHatPan,
    /// Silencio de la pista CL HAT.
    ClosedHatMute,
    /// Solo de la pista CL HAT.
    ClosedHatSolo,
    /// Nivel de la pista OP HAT.
    OpenHatLevel,
    /// Panorama de la pista OP HAT.
    OpenHatPan,
    /// Silencio de la pista OP HAT.
    OpenHatMute,
    /// Solo de la pista OP HAT.
    OpenHatSolo,
    /// Nivel de la pista LO TOM.
    LowTomLevel,
    /// Panorama de la pista LO TOM.
    LowTomPan,
    /// Silencio de la pista LO TOM.
    LowTomMute,
    /// Solo de la pista LO TOM.
    LowTomSolo,
    /// Nivel de la pista HI TOM.
    HighTomLevel,
    /// Panorama de la pista HI TOM.
    HighTomPan,
    /// Silencio de la pista HI TOM.
    HighTomMute,
    /// Solo de la pista HI TOM.
    HighTomSolo,
    /// Nivel de la pista RIM.
    RimLevel,
    /// Panorama de la pista RIM.
    RimPan,
    /// Silencio de la pista RIM.
    RimMute,
    /// Solo de la pista RIM.
    RimSolo,
    /// Afinación del KICK (Hz).
    KickTune,
    /// Caída del KICK (ms).
    KickDecay,
    /// Profundidad del barrido de tono del KICK.
    KickPunch,
    /// Saturación del KICK.
    KickDrive,
    /// Afinación de la SNARE (Hz).
    SnareTune,
    /// Caída de la SNARE (ms).
    SnareDecay,
    /// Mezcla tono ↔ ruido de la SNARE.
    SnareSnappy,
    /// Brillo del ruido de la SNARE.
    SnareTone,
    /// Cola del CLAP (ms).
    ClapDecay,
    /// Centro del paso banda del CLAP (Hz).
    ClapTone,
    /// Separación de las ráfagas del CLAP (ms).
    ClapSpread,
    /// Afinación del CL HAT (st).
    ClosedHatTune,
    /// Caída del CL HAT (ms).
    ClosedHatDecay,
    /// Corte del paso alto del CL HAT (Hz).
    ClosedHatTone,
    /// Afinación del OP HAT (st).
    OpenHatTune,
    /// Caída del OP HAT (ms).
    OpenHatDecay,
    /// Corte del paso alto del OP HAT (Hz).
    OpenHatTone,
    /// Afinación del LO TOM (Hz).
    LowTomTune,
    /// Caída del LO TOM (ms).
    LowTomDecay,
    /// Afinación del HI TOM (Hz).
    HighTomTune,
    /// Caída del HI TOM (ms).
    HighTomDecay,
    /// Afinación del RIM (Hz).
    RimTune,
    /// Caída del RIM (ms).
    RimDecay,
    /// Brillo del RIM.
    RimTone,
    /// El secuenciador dispara golpes (FR-918).
    Seq,
    /// Tempo propio (BPM).
    Tempo,
    /// Swing: fracción de la pareja de semicorcheas que dura la impar.
    Swing,
    /// Cantidad de acento (hasta +6 dB).
    Accent,
    /// Patrón elegido (0..16, se muestra 1–16).
    Pattern,
    /// Volumen general (ganancia lineal).
    Volume,
}

impl DrumParamId {
    /// Número de parámetros.
    pub const COUNT: usize = 62;
    /// Todos los parámetros, en orden de índice.
    pub const ALL: [Self; Self::COUNT] = [
        Self::KickLevel,
        Self::KickPan,
        Self::KickMute,
        Self::KickSolo,
        Self::SnareLevel,
        Self::SnarePan,
        Self::SnareMute,
        Self::SnareSolo,
        Self::ClapLevel,
        Self::ClapPan,
        Self::ClapMute,
        Self::ClapSolo,
        Self::ClosedHatLevel,
        Self::ClosedHatPan,
        Self::ClosedHatMute,
        Self::ClosedHatSolo,
        Self::OpenHatLevel,
        Self::OpenHatPan,
        Self::OpenHatMute,
        Self::OpenHatSolo,
        Self::LowTomLevel,
        Self::LowTomPan,
        Self::LowTomMute,
        Self::LowTomSolo,
        Self::HighTomLevel,
        Self::HighTomPan,
        Self::HighTomMute,
        Self::HighTomSolo,
        Self::RimLevel,
        Self::RimPan,
        Self::RimMute,
        Self::RimSolo,
        Self::KickTune,
        Self::KickDecay,
        Self::KickPunch,
        Self::KickDrive,
        Self::SnareTune,
        Self::SnareDecay,
        Self::SnareSnappy,
        Self::SnareTone,
        Self::ClapDecay,
        Self::ClapTone,
        Self::ClapSpread,
        Self::ClosedHatTune,
        Self::ClosedHatDecay,
        Self::ClosedHatTone,
        Self::OpenHatTune,
        Self::OpenHatDecay,
        Self::OpenHatTone,
        Self::LowTomTune,
        Self::LowTomDecay,
        Self::HighTomTune,
        Self::HighTomDecay,
        Self::RimTune,
        Self::RimDecay,
        Self::RimTone,
        Self::Seq,
        Self::Tempo,
        Self::Swing,
        Self::Accent,
        Self::Pattern,
        Self::Volume,
    ];

    /// Índice estable (`< COUNT`).
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Clave estable para archivos (presets). NUNCA se renombra.
    pub fn key(self) -> &'static str {
        KEYS.get(self.index()).copied().unwrap_or_default()
    }

    /// Especificación del parámetro.
    pub fn spec(self) -> &'static DrumSpec {
        SPECS.get(self.index()).unwrap_or(&FALLBACK_SPEC)
    }

    /// LEVEL de una pista.
    pub fn level(track: Track) -> Self {
        Self::per_track(track, 0)
    }

    /// PAN de una pista.
    pub fn pan(track: Track) -> Self {
        Self::per_track(track, 1)
    }

    /// MUTE de una pista.
    pub fn mute(track: Track) -> Self {
        Self::per_track(track, 2)
    }

    /// SOLO de una pista.
    pub fn solo(track: Track) -> Self {
        Self::per_track(track, 3)
    }

    /// Parámetro `offset` (0 LEVEL, 1 PAN, 2 MUTE, 3 SOLO) de una pista.
    fn per_track(track: Track, offset: usize) -> Self {
        Self::ALL
            .get(track.index() * 4 + offset)
            .copied()
            .unwrap_or(Self::KickLevel)
    }

    /// Controles de sonido propios de una pista, en el orden del panel (FR-902).
    pub const fn sound(track: Track) -> &'static [Self] {
        match track {
            Track::Kick => &[
                Self::KickTune,
                Self::KickDecay,
                Self::KickPunch,
                Self::KickDrive,
            ],
            Track::Snare => &[
                Self::SnareTune,
                Self::SnareDecay,
                Self::SnareSnappy,
                Self::SnareTone,
            ],
            Track::Clap => &[Self::ClapDecay, Self::ClapTone, Self::ClapSpread],
            Track::ClosedHat => &[
                Self::ClosedHatTune,
                Self::ClosedHatDecay,
                Self::ClosedHatTone,
            ],
            Track::OpenHat => &[Self::OpenHatTune, Self::OpenHatDecay, Self::OpenHatTone],
            Track::LowTom => &[Self::LowTomTune, Self::LowTomDecay],
            Track::HighTom => &[Self::HighTomTune, Self::HighTomDecay],
            Track::Rim => &[Self::RimTune, Self::RimDecay, Self::RimTone],
        }
    }

    /// `false` para `seq`, que no se guarda en el preset (FR-918).
    pub const fn in_preset(self) -> bool {
        !matches!(self, Self::Seq)
    }
}

/// Claves estables, por índice.
static KEYS: [&str; DrumParamId::COUNT] = [
    "kick_level",
    "kick_pan",
    "kick_mute",
    "kick_solo",
    "snare_level",
    "snare_pan",
    "snare_mute",
    "snare_solo",
    "clap_level",
    "clap_pan",
    "clap_mute",
    "clap_solo",
    "chat_level",
    "chat_pan",
    "chat_mute",
    "chat_solo",
    "ohat_level",
    "ohat_pan",
    "ohat_mute",
    "ohat_solo",
    "ltom_level",
    "ltom_pan",
    "ltom_mute",
    "ltom_solo",
    "htom_level",
    "htom_pan",
    "htom_mute",
    "htom_solo",
    "rim_level",
    "rim_pan",
    "rim_mute",
    "rim_solo",
    "kick_tune",
    "kick_decay",
    "kick_punch",
    "kick_drive",
    "snare_tune",
    "snare_decay",
    "snare_snappy",
    "snare_tone",
    "clap_decay",
    "clap_tone",
    "clap_spread",
    "chat_tune",
    "chat_decay",
    "chat_tone",
    "ohat_tune",
    "ohat_decay",
    "ohat_tone",
    "ltom_tune",
    "ltom_decay",
    "htom_tune",
    "htom_decay",
    "rim_tune",
    "rim_decay",
    "rim_tone",
    "seq",
    "tempo",
    "swing",
    "accent",
    "pattern",
    "volume",
];

/// Especificación de un parámetro de la caja.
pub type DrumSpec = ParamSpecOf<DrumParamId>;

/// Etiquetas del parámetro PATTERN (opción `i` = patrón `i + 1`).
const PATTERN_LABELS: [&str; 16] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
];

impl ParamTable for DrumParamId {
    const COUNT: usize = Self::COUNT;

    fn all() -> &'static [Self] {
        &Self::ALL
    }

    fn index(self) -> usize {
        Self::index(self)
    }

    fn key(self) -> &'static str {
        Self::key(self)
    }

    fn spec(self) -> &'static DrumSpec {
        Self::spec(self)
    }

    fn choice_label(self, index: u8) -> Option<&'static str> {
        match self {
            Self::Pattern => PATTERN_LABELS.get(usize::from(index)).copied(),
            _ => None,
        }
    }
}

const fn spec(
    id: DrumParamId,
    name: &'static str,
    range: (f32, f32, f32),
    kind: ParamKind,
    unit: Unit,
    taper: Taper,
) -> DrumSpec {
    DrumSpec {
        id,
        name,
        min: range.0,
        max: range.1,
        default: range.2,
        kind,
        unit,
        taper,
    }
}

/// Nunca se usa: `index() < COUNT` por construcción (evita un camino de panic).
const FALLBACK_SPEC: DrumSpec = spec(
    DrumParamId::KickLevel,
    "LEVEL",
    (0.0, 1.0, 0.8),
    ParamKind::Continuous,
    Unit::Percent,
    Taper::Linear,
);

static SPECS: [DrumSpec; DrumParamId::COUNT] = [
    spec(
        DrumParamId::KickLevel,
        "LEVEL",
        (0.0, 1.0, 0.8),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::KickPan,
        "PAN",
        (-1.0, 1.0, 0.0),
        ParamKind::Continuous,
        Unit::Pan,
        Taper::Linear,
    ),
    spec(
        DrumParamId::KickMute,
        "MUTE",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::KickSolo,
        "SOLO",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::SnareLevel,
        "LEVEL",
        (0.0, 1.0, 0.8),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::SnarePan,
        "PAN",
        (-1.0, 1.0, 0.0),
        ParamKind::Continuous,
        Unit::Pan,
        Taper::Linear,
    ),
    spec(
        DrumParamId::SnareMute,
        "MUTE",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::SnareSolo,
        "SOLO",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::ClapLevel,
        "LEVEL",
        (0.0, 1.0, 0.8),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::ClapPan,
        "PAN",
        (-1.0, 1.0, 0.0),
        ParamKind::Continuous,
        Unit::Pan,
        Taper::Linear,
    ),
    spec(
        DrumParamId::ClapMute,
        "MUTE",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::ClapSolo,
        "SOLO",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::ClosedHatLevel,
        "LEVEL",
        (0.0, 1.0, 0.8),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::ClosedHatPan,
        "PAN",
        (-1.0, 1.0, 0.0),
        ParamKind::Continuous,
        Unit::Pan,
        Taper::Linear,
    ),
    spec(
        DrumParamId::ClosedHatMute,
        "MUTE",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::ClosedHatSolo,
        "SOLO",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::OpenHatLevel,
        "LEVEL",
        (0.0, 1.0, 0.8),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::OpenHatPan,
        "PAN",
        (-1.0, 1.0, 0.0),
        ParamKind::Continuous,
        Unit::Pan,
        Taper::Linear,
    ),
    spec(
        DrumParamId::OpenHatMute,
        "MUTE",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::OpenHatSolo,
        "SOLO",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::LowTomLevel,
        "LEVEL",
        (0.0, 1.0, 0.8),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::LowTomPan,
        "PAN",
        (-1.0, 1.0, 0.0),
        ParamKind::Continuous,
        Unit::Pan,
        Taper::Linear,
    ),
    spec(
        DrumParamId::LowTomMute,
        "MUTE",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::LowTomSolo,
        "SOLO",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::HighTomLevel,
        "LEVEL",
        (0.0, 1.0, 0.8),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::HighTomPan,
        "PAN",
        (-1.0, 1.0, 0.0),
        ParamKind::Continuous,
        Unit::Pan,
        Taper::Linear,
    ),
    spec(
        DrumParamId::HighTomMute,
        "MUTE",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::HighTomSolo,
        "SOLO",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::RimLevel,
        "LEVEL",
        (0.0, 1.0, 0.8),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::RimPan,
        "PAN",
        (-1.0, 1.0, 0.0),
        ParamKind::Continuous,
        Unit::Pan,
        Taper::Linear,
    ),
    spec(
        DrumParamId::RimMute,
        "MUTE",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::RimSolo,
        "SOLO",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::KickTune,
        "TUNE",
        (30.0, 120.0, 50.0),
        ParamKind::Continuous,
        Unit::Hertz,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::KickDecay,
        "DECAY",
        (50.0, 2000.0, 400.0),
        ParamKind::Continuous,
        Unit::Milliseconds,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::KickPunch,
        "PUNCH",
        (0.0, 1.0, 0.5),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::KickDrive,
        "DRIVE",
        (0.0, 1.0, 0.0),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::SnareTune,
        "TUNE",
        (100.0, 400.0, 180.0),
        ParamKind::Continuous,
        Unit::Hertz,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::SnareDecay,
        "DECAY",
        (50.0, 1000.0, 200.0),
        ParamKind::Continuous,
        Unit::Milliseconds,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::SnareSnappy,
        "SNAPPY",
        (0.0, 1.0, 0.5),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::SnareTone,
        "TONE",
        (0.0, 1.0, 0.5),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::ClapDecay,
        "DECAY",
        (50.0, 1500.0, 300.0),
        ParamKind::Continuous,
        Unit::Milliseconds,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::ClapTone,
        "TONE",
        (500.0, 5000.0, 1200.0),
        ParamKind::Continuous,
        Unit::Hertz,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::ClapSpread,
        "SPREAD",
        (5.0, 30.0, 10.0),
        ParamKind::Continuous,
        Unit::Milliseconds,
        Taper::Linear,
    ),
    spec(
        DrumParamId::ClosedHatTune,
        "TUNE",
        (-12.0, 12.0, 0.0),
        ParamKind::Continuous,
        Unit::Semitones,
        Taper::Linear,
    ),
    spec(
        DrumParamId::ClosedHatDecay,
        "DECAY",
        (10.0, 500.0, 60.0),
        ParamKind::Continuous,
        Unit::Milliseconds,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::ClosedHatTone,
        "TONE",
        (2000.0, 16_000.0, 7000.0),
        ParamKind::Continuous,
        Unit::Hertz,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::OpenHatTune,
        "TUNE",
        (-12.0, 12.0, 0.0),
        ParamKind::Continuous,
        Unit::Semitones,
        Taper::Linear,
    ),
    spec(
        DrumParamId::OpenHatDecay,
        "DECAY",
        (100.0, 2000.0, 500.0),
        ParamKind::Continuous,
        Unit::Milliseconds,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::OpenHatTone,
        "TONE",
        (2000.0, 16_000.0, 7000.0),
        ParamKind::Continuous,
        Unit::Hertz,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::LowTomTune,
        "TUNE",
        (60.0, 250.0, 100.0),
        ParamKind::Continuous,
        Unit::Hertz,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::LowTomDecay,
        "DECAY",
        (50.0, 1500.0, 400.0),
        ParamKind::Continuous,
        Unit::Milliseconds,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::HighTomTune,
        "TUNE",
        (120.0, 500.0, 200.0),
        ParamKind::Continuous,
        Unit::Hertz,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::HighTomDecay,
        "DECAY",
        (50.0, 1500.0, 300.0),
        ParamKind::Continuous,
        Unit::Milliseconds,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::RimTune,
        "TUNE",
        (200.0, 1200.0, 500.0),
        ParamKind::Continuous,
        Unit::Hertz,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::RimDecay,
        "DECAY",
        (5.0, 200.0, 30.0),
        ParamKind::Continuous,
        Unit::Milliseconds,
        Taper::Logarithmic,
    ),
    spec(
        DrumParamId::RimTone,
        "TONE",
        (0.0, 1.0, 0.5),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::Seq,
        "SEQ",
        (0.0, 1.0, 0.0),
        ParamKind::Toggle,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::Tempo,
        "TEMPO",
        (40.0, 300.0, 120.0),
        ParamKind::Continuous,
        Unit::Bpm,
        Taper::Linear,
    ),
    spec(
        DrumParamId::Swing,
        "SWING",
        (0.5, 0.75, 0.5),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::Accent,
        "ACCENT",
        (0.0, 1.0, 0.5),
        ParamKind::Continuous,
        Unit::Percent,
        Taper::Linear,
    ),
    spec(
        DrumParamId::Pattern,
        "PATTERN",
        (0.0, 15.0, 0.0),
        ParamKind::Choice,
        Unit::None,
        Taper::Linear,
    ),
    spec(
        DrumParamId::Volume,
        "VOLUME",
        (0.0, 1.0, 0.8),
        ParamKind::Continuous,
        Unit::Decibels,
        Taper::Linear,
    ),
];
/// Instantánea tipada de los parámetros de la caja (la lee el hilo de audio).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumParams {
    values: [f32; DrumParamId::COUNT],
}

impl Default for DrumParams {
    fn default() -> Self {
        Self {
            values: DrumParamId::ALL.map(|id| id.spec().default),
        }
    }
}

impl DrumParams {
    /// Instantánea a partir de valores ya saneados, indexados por [`DrumParamId::index`].
    pub const fn from_values(values: [f32; DrumParamId::COUNT]) -> Self {
        Self { values }
    }

    /// Valor de un parámetro.
    pub fn get(&self, id: DrumParamId) -> f32 {
        self.values
            .get(id.index())
            .copied()
            .unwrap_or(id.spec().default)
    }

    /// Valor de un interruptor (`>= 0.5` = encendido).
    pub fn is_on(&self, id: DrumParamId) -> bool {
        self.get(id) >= 0.5
    }

    /// Fija un parámetro saneado (un valor no finito se ignora).
    pub fn set(&mut self, id: DrumParamId, value: f32) {
        if let (Ok(value), Some(slot)) =
            (id.spec().sanitize(value), self.values.get_mut(id.index()))
        {
            *slot = value;
        }
    }

    /// Todos los valores, por índice.
    pub const fn values(&self) -> &[f32; DrumParamId::COUNT] {
        &self.values
    }

    /// `true` si la pista suena según MUTE y SOLO: con algún SOLO activo solo suenan las pistas
    /// con SOLO, y MUTE siempre gana (FR-903, casos límite).
    pub fn is_audible(&self, track: Track) -> bool {
        if self.is_on(DrumParamId::mute(track)) {
            return false;
        }
        let any_solo = Track::ALL.iter().any(|t| self.is_on(DrumParamId::solo(*t)));
        !any_solo || self.is_on(DrumParamId::solo(track))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_are_stable_and_complete() {
        assert_eq!(DrumParamId::ALL.len(), 62);
        for (i, id) in DrumParamId::ALL.into_iter().enumerate() {
            assert_eq!(id.index(), i);
            assert_eq!(id.spec().id, id, "spec de {id:?}");
            assert_eq!(<DrumParamId as ParamTable>::from_key(id.key()), Some(id));
        }
        let keys: HashSet<_> = DrumParamId::ALL.iter().map(|id| id.key()).collect();
        assert_eq!(keys.len(), 62, "claves únicas");
    }

    #[test]
    fn every_param_belongs_to_exactly_one_group() {
        let mut seen = HashSet::new();
        for track in Track::ALL {
            for id in [
                DrumParamId::level(track),
                DrumParamId::pan(track),
                DrumParamId::mute(track),
                DrumParamId::solo(track),
            ]
            .iter()
            .chain(DrumParamId::sound(track))
            {
                assert!(id.key().starts_with(track.key()), "{id:?} en {track:?}");
                assert!(seen.insert(*id), "{id:?} repetido");
            }
        }
        for id in [
            DrumParamId::Seq,
            DrumParamId::Tempo,
            DrumParamId::Swing,
            DrumParamId::Accent,
            DrumParamId::Pattern,
            DrumParamId::Volume,
        ] {
            assert!(seen.insert(id));
        }
        assert_eq!(seen.len(), 62);
    }

    #[test]
    fn specs_match_the_data_model() {
        let check = |id: DrumParamId, range: (f32, f32, f32), unit: Unit, log: bool| {
            let s = id.spec();
            assert_eq!((s.min, s.max, s.default), range, "{id:?}");
            assert_eq!(s.unit, unit, "{id:?}");
            assert_eq!(s.taper == Taper::Logarithmic, log, "{id:?}");
        };
        check(
            DrumParamId::KickTune,
            (30.0, 120.0, 50.0),
            Unit::Hertz,
            true,
        );
        check(
            DrumParamId::KickDecay,
            (50.0, 2_000.0, 400.0),
            Unit::Milliseconds,
            true,
        );
        check(
            DrumParamId::ClapSpread,
            (5.0, 30.0, 10.0),
            Unit::Milliseconds,
            false,
        );
        check(
            DrumParamId::ClosedHatTune,
            (-12.0, 12.0, 0.0),
            Unit::Semitones,
            false,
        );
        check(
            DrumParamId::OpenHatTone,
            (2_000.0, 16_000.0, 7_000.0),
            Unit::Hertz,
            true,
        );
        check(
            DrumParamId::RimDecay,
            (5.0, 200.0, 30.0),
            Unit::Milliseconds,
            true,
        );
        check(DrumParamId::Tempo, (40.0, 300.0, 120.0), Unit::Bpm, false);
        check(DrumParamId::Swing, (0.5, 0.75, 0.5), Unit::Percent, false);
        check(DrumParamId::Volume, (0.0, 1.0, 0.8), Unit::Decibels, false);
        check(DrumParamId::SnarePan, (-1.0, 1.0, 0.0), Unit::Pan, false);
        assert_eq!(DrumParamId::Seq.spec().kind, ParamKind::Toggle);
        assert!((DrumParamId::Seq.spec().default).abs() < f32::EPSILON);
        assert_eq!(DrumParamId::Pattern.spec().kind, ParamKind::Choice);
        for id in DrumParamId::ALL {
            let s = id.spec();
            assert!(s.min <= s.default && s.default <= s.max, "{id:?}");
            assert!(s.taper == Taper::Linear || s.min > 0.0, "{id:?}");
        }
    }

    #[test]
    fn pattern_labels_are_one_based() {
        assert_eq!(DrumParamId::Pattern.choice_label(0), Some("1"));
        assert_eq!(DrumParamId::Pattern.choice_label(15), Some("16"));
        assert_eq!(DrumParamId::Pattern.choice_label(16), None);
        assert_eq!(DrumParamId::Tempo.choice_label(0), None);
    }

    #[test]
    fn mute_and_solo_rules() {
        let mut p = DrumParams::default();
        assert!(Track::ALL.iter().all(|t| p.is_audible(*t)));
        p.set(DrumParamId::solo(Track::Snare), 1.0);
        assert!(p.is_audible(Track::Snare) && !p.is_audible(Track::Kick));
        p.set(DrumParamId::mute(Track::Snare), 1.0);
        assert!(!p.is_audible(Track::Snare), "MUTE gana a SOLO");
    }

    #[test]
    fn set_sanitizes() {
        let mut p = DrumParams::default();
        p.set(DrumParamId::Tempo, 999.0);
        assert!((p.get(DrumParamId::Tempo) - 300.0).abs() < f32::EPSILON);
        p.set(DrumParamId::Tempo, f32::NAN);
        assert!((p.get(DrumParamId::Tempo) - 300.0).abs() < f32::EPSILON);
    }
}
