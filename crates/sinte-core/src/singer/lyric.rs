//! Letra validada (`Lyric`), sus errores y avisos, y la tokenización del texto
//! (contracts/lyric-syntax.md, «Signos»).

use crate::constants::{MAX_LYRIC_CHARS, MAX_SYLLABLES};
use thiserror::Error;

/// Texto de la letra, validado en la frontera (data-model, «Letra»).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Lyric(String);

/// Error de la letra: lo que ve el usuario, en español.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LyricError {
    /// Sin texto.
    #[error("La letra está vacía.")]
    Empty,
    /// Más de [`MAX_LYRIC_CHARS`] caracteres.
    #[error("La letra tiene más de {MAX_LYRIC_CHARS} caracteres.")]
    TooLong,
    /// Un carácter de control que no es un salto de línea ni un tabulador.
    #[error("La letra tiene un carácter de control en la posición {position}.")]
    ControlChar {
        /// Posición (1 = primer carácter).
        position: usize,
    },
    /// Más de [`MAX_SYLLABLES`] sílabas.
    #[error("La letra tiene más de {MAX_SYLLABLES} sílabas.")]
    TooManySyllables,
    /// Una sílaba de más de 8 fonemas.
    #[error("No se puede cantar la sílaba de «{word}»: tiene demasiados sonidos.")]
    SyllableTooLong {
        /// Palabra.
        word: String,
    },
    /// Un `_` que no está entre una sílaba que termina en vocal y otra que empieza en vocal.
    #[error("El «_» de la posición {position} tiene que estar entre dos vocales.")]
    BadJoin {
        /// Posición del `_`.
        position: usize,
    },
    /// Un corte manual que deja una parte sin vocal.
    #[error("El corte manual de «{word}» deja una parte sin vocal.")]
    BadCut {
        /// Palabra.
        word: String,
    },
}

impl LyricError {
    /// Nombre estable de la variante, para los logs (`lyric_rejected.reason`).
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::ControlChar { .. } => "control_char",
            Self::TooManySyllables => "too_many_syllables",
            Self::SyllableTooLong { .. } => "syllable_too_long",
            Self::BadJoin { .. } => "bad_join",
            Self::BadCut { .. } => "bad_cut",
        }
    }
}

/// Aviso: la letra se canta igual, pero algo se ignoró o quedó sin cantar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LyricWarning {
    /// Un carácter que no es del español se descartó.
    IgnoredChar {
        /// Carácter.
        ch: char,
        /// Posición (1 = primer carácter).
        position: usize,
    },
    /// Una palabra sin vocal se descartó.
    IgnoredWord {
        /// Palabra.
        word: String,
        /// Posición de su primer carácter.
        position: usize,
    },
    /// Sílabas que sobraron al repartir la letra sobre las notas.
    UnsungSyllables {
        /// Cuántas.
        count: usize,
    },
}

impl std::fmt::Display for LyricWarning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::IgnoredChar { ch, position } => {
                write!(f, "Se ignoró «{ch}» en la posición {position}.")
            }
            Self::IgnoredWord { word, position } => write!(
                f,
                "Se ignoró «{word}» en la posición {position}: no tiene vocal."
            ),
            Self::UnsungSyllables { count } => write!(f, "{count} sílabas quedaron sin nota."),
        }
    }
}

impl Lyric {
    /// Valida el texto: no vacío, como mucho [`MAX_LYRIC_CHARS`] caracteres y sin caracteres de
    /// control salvo salto de línea, retorno de carro y tabulador. Lo guarda tal cual.
    ///
    /// # Errors
    /// [`LyricError::Empty`], [`LyricError::TooLong`] o [`LyricError::ControlChar`].
    pub fn parse(text: &str) -> Result<Self, LyricError> {
        if text.trim().is_empty() {
            return Err(LyricError::Empty);
        }
        if text.chars().count() > MAX_LYRIC_CHARS {
            return Err(LyricError::TooLong);
        }
        if let Some(index) = text
            .chars()
            .position(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            return Err(LyricError::ControlChar {
                position: index + 1,
            });
        }
        Ok(Self(text.to_owned()))
    }

    /// El texto tal como lo escribió el usuario.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Lyric {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Pieza de la letra después de tokenizar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Token {
    /// Palabra normalizada (minúsculas, tildes compuestas). `/` marca un corte manual.
    Word {
        /// Letras y cortes.
        text: String,
        /// Posición de su primer carácter.
        position: usize,
    },
    /// `-` suelto: melisma.
    Melisma,
    /// `_`: sinalefa entre la sílaba anterior y la siguiente.
    Join {
        /// Posición del `_`.
        position: usize,
    },
    /// Fin de frase (puntuación o salto de línea): reinicia el contexto de las oclusivas.
    Break,
}

/// `true` si `c` es una letra del alfabeto del español (ya en minúsculas).
pub(crate) fn is_spanish_letter(c: char) -> bool {
    c.is_ascii_lowercase() || matches!(c, 'á' | 'é' | 'í' | 'ó' | 'ú' | 'ü' | 'ñ')
}

/// Signos que cierran una frase.
fn is_phrase_break(c: char) -> bool {
    matches!(c, ',' | '.' | ';' | ':' | '?' | '!' | '\n')
}

/// Signos que se ignoran sin aviso (y separan palabras).
fn is_silent_sign(c: char) -> bool {
    matches!(
        c,
        '¿' | '¡' | '«' | '»' | '"' | '\'' | '(' | ')' | '’' | '‘' | '“' | '”'
    )
}

/// Minúsculas y tildes compuestas; cada carácter lleva su posición en el texto original.
fn normalize(text: &str) -> Vec<(char, usize)> {
    let mut out: Vec<(char, usize)> = Vec::with_capacity(text.len());
    for (index, c) in text.chars().enumerate() {
        let combined = match (out.last().map(|(prev, _)| *prev), c) {
            (Some(prev), '\u{0301}') => acute(prev),
            (Some('u'), '\u{0308}') => Some('ü'),
            (Some('n'), '\u{0303}') => Some('ñ'),
            _ => None,
        };
        if let Some(letter) = combined {
            if let Some(last) = out.last_mut() {
                last.0 = letter;
            }
            continue;
        }
        for lower in c.to_lowercase() {
            out.push((lower, index + 1));
        }
    }
    out
}

/// Vocal con tilde aguda.
const fn acute(c: char) -> Option<char> {
    match c {
        'a' => Some('á'),
        'e' => Some('é'),
        'i' => Some('í'),
        'o' => Some('ó'),
        'u' => Some('ú'),
        _ => None,
    }
}

/// Tokeniza el texto (contracts/lyric-syntax.md, «Signos»). Los caracteres que no son del
/// español se descartan y se informan en `warnings`.
pub(crate) fn tokenize(text: &str, warnings: &mut Vec<LyricWarning>) -> Vec<Token> {
    let chars = normalize(text);
    let mut tokens = Vec::new();
    let mut word = String::new();
    let mut word_pos = 0;
    let letter_at = |i: usize| chars.get(i).is_some_and(|(c, _)| is_spanish_letter(*c));
    let flush = |word: &mut String, word_pos: usize, tokens: &mut Vec<Token>| {
        let text = word.trim_matches('/').to_owned();
        if !text.is_empty() {
            tokens.push(Token::Word {
                text,
                position: word_pos,
            });
        }
        word.clear();
    };
    for (i, &(c, position)) in chars.iter().enumerate() {
        if is_spanish_letter(c) {
            if word.is_empty() {
                word_pos = position;
            }
            word.push(c);
            continue;
        }
        let inside = i > 0 && letter_at(i - 1) && letter_at(i + 1) && !word.is_empty();
        match c {
            '-' | '/' if inside => word.push('/'),
            '-' => {
                flush(&mut word, word_pos, &mut tokens);
                tokens.push(Token::Melisma);
            }
            '_' => {
                flush(&mut word, word_pos, &mut tokens);
                tokens.push(Token::Join { position });
            }
            c if is_phrase_break(c) => {
                flush(&mut word, word_pos, &mut tokens);
                tokens.push(Token::Break);
            }
            c if c.is_whitespace() || is_silent_sign(c) || c == '/' => {
                flush(&mut word, word_pos, &mut tokens);
            }
            c => warnings.push(LyricWarning::IgnoredChar { ch: c, position }),
        }
    }
    flush(&mut word, word_pos, &mut tokens);
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<Token> {
        let mut warnings = Vec::new();
        tokenize(text, &mut warnings)
    }

    #[test]
    fn parse_validates_the_text() {
        assert_eq!(Lyric::parse(""), Err(LyricError::Empty));
        assert_eq!(Lyric::parse("  \n "), Err(LyricError::Empty));
        assert_eq!(
            Lyric::parse(&"a".repeat(MAX_LYRIC_CHARS + 1)),
            Err(LyricError::TooLong)
        );
        assert!(Lyric::parse(&"á".repeat(MAX_LYRIC_CHARS)).is_ok());
        assert_eq!(
            Lyric::parse("la\u{7}la"),
            Err(LyricError::ControlChar { position: 3 })
        );
        let lyric = Lyric::parse("Canta y\nno llores\r\n\t").unwrap();
        assert_eq!(lyric.as_str(), "Canta y\nno llores\r\n\t");
    }

    #[test]
    fn signs_become_tokens() {
        assert_eq!(
            words("ca-sa a - mor"),
            vec![
                Token::Word {
                    text: "ca/sa".into(),
                    position: 1
                },
                Token::Word {
                    text: "a".into(),
                    position: 7
                },
                Token::Melisma,
                Token::Word {
                    text: "mor".into(),
                    position: 11
                },
            ]
        );
        assert_eq!(
            words("la_a, MAMÁ"),
            vec![
                Token::Word {
                    text: "la".into(),
                    position: 1
                },
                Token::Join { position: 3 },
                Token::Word {
                    text: "a".into(),
                    position: 4
                },
                Token::Break,
                Token::Word {
                    text: "mamá".into(),
                    position: 7
                },
            ]
        );
    }

    #[test]
    fn decomposed_accents_are_combined() {
        let tokens = words("cancio\u{0301}n pingu\u{0308}ino nin\u{0303}o");
        let texts: Vec<_> = tokens
            .iter()
            .filter_map(|t| match t {
                Token::Word { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, ["canción", "pingüino", "niño"]);
    }

    #[test]
    fn unknown_characters_are_reported() {
        let mut warnings = Vec::new();
        let tokens = tokenize("ho@la ¿qué?", &mut warnings);
        assert_eq!(
            warnings,
            vec![LyricWarning::IgnoredChar {
                ch: '@',
                position: 3
            }]
        );
        assert_eq!(
            tokens.first(),
            Some(&Token::Word {
                text: "hola".into(),
                position: 1
            })
        );
        assert_eq!(tokens.last(), Some(&Token::Break));
    }
}
