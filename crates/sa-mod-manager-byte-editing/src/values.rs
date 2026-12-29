//! What bytes mean as a number or a text, and the bytes a number or a text is made of.

mod numbers;
mod texts;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

pub use self::numbers::{Endian, Number, NumberKind};
pub use self::texts::TextKind;

use crate::search::BytePattern;

/// What a value is, as it is asked for in one word: `u32`, `f32be`, `text`, `utf16`, `hex`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ValueKind
{
    Number(NumberKind, Endian),
    Text(TextKind),
    Bytes,
}

impl ValueKind
{
    /// # Errors
    /// When there is no kind of that name.
    pub fn parse(name: &str) -> Result<Self, String>
    {
        let name = name.trim().to_ascii_lowercase();
        if matches!(name.as_str(), "hex" | "bytes" | "aob")
        {
            return Ok(Self::Bytes);
        }
        if let Some(text) = TextKind::from_id(&name)
        {
            return Ok(Self::Text(text));
        }
        let (plain, endian) = match (name.strip_suffix("be"), name.strip_suffix("le"))
        {
            (Some(plain), _) => (plain, Endian::Big),
            (_, Some(plain)) => (plain, Endian::Little),
            _ => (name.as_str(), Endian::Little),
        };
        return NumberKind::from_id(plain).map(|number| return Self::Number(number, endian)).ok_or_else(|| {
            let numbers = NumberKind::ALL.map(NumberKind::id).join(", ");
            let texts = TextKind::ALL.map(TextKind::id).join(", ");
            return format!("`{name}` is no kind of value; there are {numbers} (with `be` after it for the big end first), {texts} and hex");
        });
    }

    #[must_use]
    pub fn id(self) -> String
    {
        return match self
        {
            Self::Number(number, Endian::Little) => number.id().to_string(),
            Self::Number(number, Endian::Big) => format!("{}be", number.id()),
            Self::Text(text) => text.id().to_string(),
            Self::Bytes => "hex".to_string(),
        };
    }

    /// The bytes that `text` stands for.
    ///
    /// # Errors
    /// When `text` is no such value.
    pub fn encode(self, text: &str) -> Result<Vec<u8>, String>
    {
        return match self
        {
            Self::Number(number, endian) => number.encode(number.parse(text)?, endian),
            Self::Text(kind) => kind.encode(text),
            Self::Bytes => BytePattern::parse(text)?.exact_bytes().ok_or_else(|| return "`?` stands for no byte that could be written".to_string()),
        };
    }

    /// The bytes that `text` stands for in a place of `length` bytes. After a text that is shorter come zeros.
    ///
    /// # Errors
    /// When `text` is no such value, or has no room there.
    pub fn encode_for(self, text: &str, length: usize) -> Result<Vec<u8>, String>
    {
        let mut bytes = self.encode(text)?;
        if matches!(self, Self::Text(_)) && bytes.len() < length
        {
            bytes.resize(length, 0);
        }
        if bytes.len() != length
        {
            return Err(format!("`{text}` takes {} bytes, and the place has {length}", bytes.len()));
        }
        return Ok(bytes);
    }

    /// What `bytes` say when they are of this kind.
    #[must_use]
    pub fn show(self, bytes: &[u8]) -> Option<String>
    {
        return match self
        {
            Self::Number(number, endian) => number.decode(bytes, endian).map(|found| return found.to_string()),
            Self::Text(kind) => Some(kind.decode(bytes)),
            Self::Bytes => Some(hex(bytes)),
        };
    }

    /// How many bytes one value takes, where that does not depend on the value.
    #[must_use]
    pub fn length(self) -> Option<usize>
    {
        return match self
        {
            Self::Number(number, _) => Some(number.length()),
            Self::Text(_) | Self::Bytes => None,
        };
    }
}

/// `value` as it is asked for in one word, `kind:value`: `u32:100`, `text:Hello`,
/// `hex:DE AD`. Without a kind it is taken for bytes in hex.
///
/// # Errors
/// When the kind is unknown or the value none of that kind.
pub fn parse_typed(value: &str) -> Result<(ValueKind, String), String>
{
    return match value.split_once(':')
    {
        Some((kind, text)) => Ok((ValueKind::parse(kind)?, text.to_string())),
        None => Ok((ValueKind::Bytes, value.to_string())),
    };
}

/// `DE AD BE EF`
#[must_use]
pub fn hex(bytes: &[u8]) -> String
{
    return bytes.iter().map(|byte| return format!("{byte:02X}")).collect::<Vec<_>>().join(" ");
}

/// A whole number as people write one: `4660`, `0x1234`, `1234h`, `0b1010`, `-5`, with `_` or `'` between digits.
///
/// # Errors
/// When it is none.
pub fn parse_whole(text: &str) -> Result<i128, String>
{
    let cleaned: String = text.trim().chars().filter(|character| return !matches!(character, '_' | '\'')).collect();
    let refused = || return format!("`{text}` is no whole number");
    let (is_negative, digits) = cleaned.strip_prefix('-').map_or((false, cleaned.as_str()), |digits| return (true, digits));
    let lower = digits.to_ascii_lowercase();
    let (radix, digits) = match lower.as_bytes()
    {
        [b'0', b'x', ..] => (16, lower.trim_start_matches("0x")),
        [b'$', ..] => (16, lower.trim_start_matches('$')),
        [b'0', b'b', ..] => (2, lower.trim_start_matches("0b")),
        [b'0', b'o', ..] => (8, lower.trim_start_matches("0o")),
        [.., b'h'] => (16, lower.trim_end_matches('h')),
        _ => (10, lower.as_str()),
    };
    if digits.starts_with('+') || digits.starts_with('-')
    {
        return Err(refused());
    }
    let number = i128::from_str_radix(digits, radix).map_err(|_| return refused())?;
    return Ok(if is_negative { number.saturating_neg() } else { number });
}

/// A place: a whole number that is not negative.
///
/// # Errors
/// When it is none.
pub fn parse_place(text: &str) -> Result<u64, String>
{
    return u64::try_from(parse_whole(text)?).map_err(|_| return format!("`{text}` is no place"));
}
