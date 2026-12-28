//! Bytes written out for people, and as the source text of other languages.

use crate::values::hex;

/// How bytes are put into words when they are copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyStyle
{
    Hex,
    Text,
    C,
    Rust,
    Python,
    Base64,
}

impl CopyStyle
{
    pub const ALL: [Self; 6] = [Self::Hex, Self::Text, Self::C, Self::Rust, Self::Python, Self::Base64];

    #[must_use]
    pub fn id(self) -> &'static str
    {
        return match self
        {
            Self::Hex => "hex",
            Self::Text => "text",
            Self::C => "c",
            Self::Rust => "rust",
            Self::Python => "python",
            Self::Base64 => "base64",
        };
    }

    #[must_use]
    pub fn from_id(name: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|style| return style.id() == name);
    }

    #[must_use]
    pub fn write(self, bytes: &[u8]) -> String
    {
        let listed = || {
            let rows = bytes.chunks(12).map(|row| {
                return row.iter().map(|byte| return format!("0x{byte:02X}")).collect::<Vec<_>>().join(", ");
            });
            return rows.collect::<Vec<_>>().join(",\n    ");
        };
        return match self
        {
            Self::Hex => hex(bytes),
            Self::Text => readable(bytes),
            Self::C => format!("unsigned char data[{}] = {{\n    {}\n}};", bytes.len(), listed()),
            Self::Rust => format!("const DATA: [u8; {}] = [\n    {}\n];", bytes.len(), listed()),
            Self::Python => format!("data = bytes([\n    {}\n])", listed()),
            Self::Base64 => base64(bytes),
        };
    }
}

/// The bytes as characters, with a dot for each that has none.
#[must_use]
pub fn readable(bytes: &[u8]) -> String
{
    return bytes.iter().map(|byte| return if byte.is_ascii_graphic() || *byte == b' ' { char::from(*byte) } else { '.' }).collect();
}

/// Rows of `columns` bytes: the place, the bytes, and the characters. `??` stands where nothing can be read.
#[must_use]
pub fn rows(at: u64, bytes: &[Option<u8>], columns: usize) -> Vec<String>
{
    let columns = columns.max(1);
    let last = at.saturating_add(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    let digits = if last > u64::from(u32::MAX) { 16 } else { 8 };
    let mut place = at;
    let mut rows = Vec::new();
    for row in bytes.chunks(columns)
    {
        let mut line = format!("{place:0digits$X}  ");
        for index in 0..columns
        {
            let shown = match row.get(index)
            {
                Some(Some(byte)) => format!("{byte:02X} "),
                Some(None) => "?? ".to_string(),
                None => "   ".to_string(),
            };
            line.push_str(&shown);
            if index % 8 == 7 && index.saturating_add(1) < columns
            {
                line.push(' ');
            }
        }
        let characters: Vec<u8> = row.iter().map(|byte| return byte.unwrap_or(0)).collect();
        line.push(' ');
        line.push_str(&readable(&characters));
        rows.push(line);
        place = place.saturating_add(u64::try_from(columns).unwrap_or(u64::MAX));
    }
    return rows;
}

const BASE64_LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(bytes: &[u8]) -> String
{
    let mut text = String::new();
    for three in bytes.chunks(3)
    {
        let byte = |index: usize| return u32::from(three.get(index).copied().unwrap_or(0));
        let bits = (byte(0) << 16) | (byte(1) << 8) | byte(2);
        for (index, shift) in [18_u32, 12, 6, 0].into_iter().enumerate()
        {
            let letter = usize::try_from(bits.checked_shr(shift).unwrap_or(0) & 0x3F).ok().and_then(|letter| return BASE64_LETTERS.get(letter));
            let is_there = index <= three.len();
            text.push(letter.filter(|_| return is_there).map_or('=', |letter| return char::from(*letter)));
        }
    }
    return text;
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    #[test]
    fn a_row_has_the_place_the_bytes_and_the_characters()
    {
        let bytes: Vec<Option<u8>> = b"BLOCK\0\x01 save".iter().copied().map(Some).chain([None]).collect();
        assert_eq!(rows(0x20, &bytes, 8), [
            "00000020  42 4C 4F 43 4B 00 01 20  BLOCK.. ",
            "00000028  73 61 76 65 ??           save.",
        ]);
        let [row] = <[String; 1]>::try_from(rows(0x1_0000_0000, &[Some(0)], 1)).expect("one row");
        assert_eq!(row, "0000000100000000  00  .");
    }

    #[test]
    fn bytes_are_copied_as_other_languages_write_them()
    {
        assert_eq!(CopyStyle::C.write(&[1, 0xFF]), "unsigned char data[2] = {\n    0x01, 0xFF\n};");
        assert_eq!(CopyStyle::Rust.write(&[1]), "const DATA: [u8; 1] = [\n    0x01\n];");
        for (plain, coded) in [("", ""), ("M", "TQ=="), ("Ma", "TWE="), ("Man", "TWFu"), ("Many", "TWFueQ==")]
        {
            assert_eq!(CopyStyle::Base64.write(plain.as_bytes()), coded);
        }
    }
}
