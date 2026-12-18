//! `prefix.map` de los bancos multitono: `<nota>\t<prefijo>\t<sufijo>` por línea.

use sinte_core::constants::MAX_BANK_PITCHES;

/// Un tono: prefijo, sufijo y altura media (Hz) de las notas que lo usan.
#[derive(Debug, Clone, PartialEq)]
pub struct PitchVariant {
    /// Prefijo del alias.
    pub prefix: String,
    /// Sufijo del alias.
    pub suffix: String,
    /// Altura media.
    pub hz: f32,
}

/// Altura de una nota escrita como `C4`, `A#3`.
fn note_hz(name: &str) -> Option<f32> {
    let mut chars = name.chars();
    let letter = chars.next()?;
    let base: i32 = match letter.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = chars.collect();
    let (shift, octave) = match rest.strip_prefix('#') {
        Some(o) => (1, o),
        None => (0, rest.as_str()),
    };
    let octave: i32 = octave.parse().ok()?;
    let midi = (octave + 1) * 12 + base + shift;
    #[allow(clippy::cast_precision_loss)] // notas MIDI chicas
    let semis = (midi - 69) as f32;
    Some(440.0 * (semis / 12.0).exp2())
}

/// Tonos de un `prefix.map` (como mucho [`MAX_BANK_PITCHES`]); vacío si todas las notas usan el
/// mismo prefijo y sufijo.
pub fn parse(text: &str) -> Vec<PitchVariant> {
    let mut groups: Vec<(String, String, Vec<f32>)> = Vec::new();
    for line in text.lines() {
        let mut parts = line.split('\t');
        let (Some(note), Some(prefix)) = (parts.next(), parts.next()) else {
            continue;
        };
        let suffix = parts.next().unwrap_or("").trim().to_owned();
        let Some(hz) = note_hz(note.trim()) else {
            continue;
        };
        let prefix = prefix.trim().to_owned();
        if let Some((_, _, notes)) = groups
            .iter_mut()
            .find(|(p, s, _)| *p == prefix && *s == suffix)
        {
            notes.push(hz);
        } else if groups.len() < MAX_BANK_PITCHES {
            groups.push((prefix, suffix, vec![hz]));
        }
    }
    if groups.len() <= 1 {
        return Vec::new();
    }
    groups
        .into_iter()
        .map(|(prefix, suffix, notes)| {
            let mean_log = notes.iter().map(|h| h.log2()).sum::<f32>()
                / f32::from(u16::try_from(notes.len()).unwrap_or(1));
            PitchVariant {
                prefix,
                suffix,
                hz: mean_log.exp2(),
            }
        })
        .collect()
}

/// Tono de un alias y el alias sin prefijo ni sufijo (gana el más largo que coincide).
pub fn split<'a>(alias: &'a str, variants: &[PitchVariant]) -> (usize, &'a str) {
    let mut best: Option<(usize, usize, &'a str)> = None;
    for (i, v) in variants.iter().enumerate() {
        if v.prefix.is_empty() && v.suffix.is_empty() {
            continue;
        }
        if let Some(base) = alias
            .strip_prefix(v.prefix.as_str())
            .and_then(|a| a.strip_suffix(v.suffix.as_str()))
            && !base.is_empty()
        {
            let weight = v.prefix.len() + v.suffix.len();
            if best.is_none_or(|(_, w, _)| weight > w) {
                best = Some((i, weight, base));
            }
        }
    }
    best.map_or_else(
        || {
            let plain = variants
                .iter()
                .position(|v| v.prefix.is_empty() && v.suffix.is_empty())
                .unwrap_or(0);
            (plain, alias)
        },
        |(i, _, base)| (i, base),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_and_groups() {
        assert!((note_hz("A4").unwrap() - 440.0).abs() < 0.01);
        assert!((note_hz("C#4").unwrap() - 277.18).abs() < 0.1);
        let map = "C4\t\t_L\nD4\t\t_L\nC5\t\t_H\nD5\t\t_H\n";
        let v = parse(map);
        assert_eq!(v.len(), 2);
        assert_eq!(split("ka_H", &v), (1, "ka"));
        assert_eq!(split("ka_L", &v), (0, "ka"));
        assert_eq!(parse("C4\t\t\nD4\t\t\n"), Vec::new());
    }
}
