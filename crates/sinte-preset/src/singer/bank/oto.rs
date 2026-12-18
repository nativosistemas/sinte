//! Líneas de `oto.ini` (contracts/oto-format.md).

use sinte_core::constants::MAX_OTO_LINE_BYTES;

/// Una línea de `oto.ini`, con los tiempos en ms.
#[derive(Debug, Clone, PartialEq)]
pub struct OtoEntry {
    /// Nombre del WAV (relativo a la carpeta del `oto.ini`).
    pub wav: String,
    /// Alias (si estaba vacío, el nombre del WAV sin extensión).
    pub alias: String,
    /// Comienzo.
    pub offset_ms: f64,
    /// Zona fija.
    pub consonant_ms: f64,
    /// Corte (negativo: largo desde `offset`; positivo: lo que se descarta al final; 0: hasta el final).
    pub cutoff_ms: f64,
    /// Pre-ataque.
    pub preutterance_ms: f64,
    /// Solapamiento (negativo → 0).
    pub overlap_ms: f64,
}

/// Lee una línea. `None` si no se entiende.
pub fn parse_line(line: &str) -> Option<OtoEntry> {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.trim().is_empty() || line.len() > MAX_OTO_LINE_BYTES {
        return None;
    }
    let (wav, rest) = line.split_once('=')?;
    let wav = wav.trim();
    if wav.is_empty() {
        return None;
    }
    let mut fields = rest.split(',');
    let alias = fields.next()?.trim();
    let mut nums = [0.0f64; 5];
    for slot in &mut nums {
        let raw = fields.next().unwrap_or("").trim();
        *slot = if raw.is_empty() {
            0.0
        } else {
            raw.parse().ok()?
        };
        if !slot.is_finite() || slot.abs() > 1.0e7 {
            return None;
        }
    }
    let [
        offset_ms,
        consonant_ms,
        cutoff_ms,
        preutterance_ms,
        overlap_ms,
    ] = nums;
    if offset_ms < 0.0 || consonant_ms < 0.0 || preutterance_ms < 0.0 {
        return None;
    }
    let stem = wav.rsplit_once('.').map_or(wav, |(s, _)| s);
    Some(OtoEntry {
        wav: wav.to_owned(),
        alias: if alias.is_empty() { stem } else { alias }.to_owned(),
        offset_ms,
        consonant_ms,
        cutoff_ms,
        preutterance_ms,
        overlap_ms: overlap_ms.max(0.0),
    })
}

/// `true` si el nombre del WAV no intenta salir de la carpeta.
pub fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['/', '\\'])
        && !name.contains(['\\', ':', '\0'])
        && name
            .split('/')
            .all(|part| !part.is_empty() && part != ".." && part != ".")
}

#[cfg(test)]
#[allow(clippy::float_cmp)] // valores exactos leídos del texto
mod tests {
    use super::*;

    #[test]
    fn parses_camila_lines() {
        let e = parse_line("arr.wav=arr,87,105,285,74,50").unwrap();
        assert_eq!((e.wav.as_str(), e.alias.as_str()), ("arr.wav", "arr"));
        assert_eq!(e.cutoff_ms, 285.0);
        let e = parse_line("bra2.wav=bra2,0,200,300,28,-11\r").unwrap();
        assert_eq!(e.overlap_ms, 0.0);
        let e = parse_line("ka.wav=,10,20,-100,30,5").unwrap();
        assert_eq!(e.alias, "ka");
        assert!(parse_line("sin igual").is_none());
        assert!(parse_line("a.wav=a,x,1,1,1,1").is_none());
        assert!(parse_line("a.wav=a,-5,1,1,1,1").is_none());
        assert!(parse_line("a.wav=a,NaN,1,1,1,1").is_none());
    }

    #[test]
    fn rejects_names_outside_the_folder() {
        assert!(safe_name("ka.wav"));
        assert!(safe_name("vcv/_akasatana.wav"));
        for bad in [
            "../x.wav",
            "/etc/x.wav",
            "a\\b.wav",
            "C:x.wav",
            "a//b.wav",
            "./a.wav",
            "",
        ] {
            assert!(!safe_name(bad), "{bad}");
        }
    }
}
