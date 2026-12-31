//! Textos escritos por personas, con sus límites.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Alfabeto de los códigos: base 32 de Crockford, sin letras que se confundan con números.
const CODE_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Diez símbolos son 50 bits: inviable de adivinar contra un servidor.
const CODE_LENGTH: usize = 10;
const MAX_NAME_CHARS: usize = 24;
const MAX_CHAT_CHARS: usize = 500;

/// El texto no cumple el formato.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum InvalidText {
    /// No es un código de sala.
    #[error("not a room code")]
    Code,
    /// Está vacío.
    #[error("the text is empty")]
    Empty,
    /// Es demasiado largo.
    #[error("the text is too long")]
    TooLong,
}

/// Código de una sala. Se escribe `ABCDE-12345`; se aceptan minúsculas y sin guion.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RoomCode(String);

impl RoomCode {
    /// Construye un código a partir de bits aleatorios.
    #[must_use]
    pub fn from_random(bits: u64) -> Self {
        let symbol =
            |i| char::from(CODE_ALPHABET[(bits >> (i * 5)) as usize % CODE_ALPHABET.len()]);
        Self::from_symbols((0..CODE_LENGTH).map(symbol))
    }

    fn from_symbols(symbols: impl Iterator<Item = char>) -> Self {
        let mut code: String = symbols.collect();
        code.insert(CODE_LENGTH / 2, '-');
        Self(code)
    }
}

impl FromStr for RoomCode {
    type Err = InvalidText;

    fn from_str(text: &str) -> Result<Self, InvalidText> {
        let symbols: Vec<char> = text
            .chars()
            .filter(|c| !matches!(c, '-' | ' '))
            .map(|c| match c.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                other => other,
            })
            .take(CODE_LENGTH + 1)
            .collect();
        let is_symbol = |c: &char| u8::try_from(*c).is_ok_and(|b| CODE_ALPHABET.contains(&b));
        if symbols.len() == CODE_LENGTH && symbols.iter().all(is_symbol) {
            Ok(Self::from_symbols(symbols.into_iter()))
        } else {
            Err(InvalidText::Code)
        }
    }
}

impl fmt::Display for RoomCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Nombre visible de un miembro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Name(String);

/// Mensaje de chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ChatText(String);

/// Quita lo invisible, que serviría para suplantar nombres o descolocar la interfaz.
fn clean(text: &str, max_chars: usize) -> Result<String, InvalidText> {
    let visible: String = text.chars().filter(|c| !is_invisible(*c)).collect();
    let visible = visible.trim();
    if visible.is_empty() {
        return Err(InvalidText::Empty);
    }
    if visible.chars().count() > max_chars {
        return Err(InvalidText::TooLong);
    }
    Ok(visible.to_owned())
}

fn is_invisible(c: char) -> bool {
    // Los rangos son: ancho cero y dirección del texto, separadores de línea, aislantes de
    // dirección y marca de orden de bytes. Se conserva U+200D porque une emojis compuestos.
    c.is_control()
        || matches!(c, '\u{200B}' | '\u{200C}' | '\u{200E}' | '\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}')
}

impl FromStr for Name {
    type Err = InvalidText;

    fn from_str(text: &str) -> Result<Self, InvalidText> {
        clean(text, MAX_NAME_CHARS).map(Self)
    }
}

impl FromStr for ChatText {
    type Err = InvalidText;

    fn from_str(text: &str) -> Result<Self, InvalidText> {
        clean(text, MAX_CHAT_CHARS).map(Self)
    }
}

macro_rules! string_conversions {
    ($($type:ty),*) => {$(
        impl TryFrom<String> for $type {
            type Error = InvalidText;

            fn try_from(text: String) -> Result<Self, InvalidText> {
                text.parse()
            }
        }

        impl From<$type> for String {
            fn from(value: $type) -> Self {
                value.0
            }
        }

        impl AsRef<str> for $type {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }
    )*};
}

string_conversions!(RoomCode, Name, ChatText);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_survive_being_typed_by_a_person() {
        let code = RoomCode::from_random(0x0003_1415_9265_3589);
        let shown = code.to_string();
        assert_eq!(shown.len(), 11);
        assert_eq!(shown.parse::<RoomCode>().unwrap(), code);
        assert_eq!(shown.to_lowercase().parse::<RoomCode>().unwrap(), code);
        assert_eq!(shown.replace('-', " ").parse::<RoomCode>().unwrap(), code);
        assert_eq!("O0iL1-ABCDE".parse(), "00111-ABCDE".parse::<RoomCode>());
    }

    #[test]
    fn malformed_codes_are_rejected() {
        for bad in [
            "",
            "ABCDE",
            "ABCDE-123456",
            "ABCDE-1234U",
            "ABCDE/1234",
            "ÁBCDE-12345",
        ] {
            assert_eq!(bad.parse::<RoomCode>(), Err(InvalidText::Code), "{bad}");
        }
    }

    #[test]
    fn names_are_trimmed_and_bounded() {
        assert_eq!("  Ana \n".parse::<Name>().unwrap().as_ref(), "Ana");
        assert_eq!(
            "\u{202E}ana\u{200B}".parse::<Name>().unwrap().as_ref(),
            "ana"
        );
        assert_eq!(" \u{200B} ".parse::<Name>(), Err(InvalidText::Empty));
        assert!("ñ".repeat(24).parse::<Name>().is_ok());
        assert_eq!("ñ".repeat(25).parse::<Name>(), Err(InvalidText::TooLong));
    }
}
