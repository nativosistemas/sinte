//! Texto de los bancos de UTAU (research R2): BOM (UTF-8, UTF-16 LE/BE) → UTF-8 válido →
//! Shift-JIS.

use encoding_rs::{Encoding, SHIFT_JIS};

/// Texto decodificado y si hubo caracteres que no se pudieron leer.
pub fn decode(bytes: &[u8]) -> (String, bool) {
    if let Some((encoding, bom)) = Encoding::for_bom(bytes) {
        let (text, had_errors) =
            encoding.decode_without_bom_handling(bytes.get(bom..).unwrap_or(&[]));
        return (text.into_owned(), had_errors);
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return (text.to_owned(), false);
    }
    let (text, _, had_errors) = SHIFT_JIS.decode(bytes);
    (text.into_owned(), had_errors)
}

/// Quita caracteres de control (salvo saltos de línea y tabuladores) y recorta a `max` bytes en
/// un límite de carácter.
pub fn clean(text: &str, max: usize) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_control() && !matches!(c, '\n' | '\t') {
            continue;
        }
        if out.len() + c.len_utf8() > max {
            break;
        }
        out.push(c);
    }
    out.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_usual_encodings() {
        assert_eq!(decode("a ka=1".as_bytes()), ("a ka=1".to_owned(), false));
        let (sjis, _, _) = SHIFT_JIS.encode("か.wav=- か,1,2,3,4,5");
        assert_eq!(decode(&sjis).0, "か.wav=- か,1,2,3,4,5");
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("Name: Camila".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        assert_eq!(decode(&utf16).0, "Name: Camila");
        let bom8: Vec<u8> = [0xEF, 0xBB, 0xBF].into_iter().chain(*b"ok").collect();
        assert_eq!(decode(&bom8).0, "ok");
    }

    #[test]
    fn clean_strips_controls_and_limits() {
        assert_eq!(clean("a\u{7}b\r\nc", 100), "ab\nc");
        assert_eq!(clean("ñañaña", 4), "ña");
    }
}
