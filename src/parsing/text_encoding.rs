use crate::prelude::*;

/// Decode bytes the game or a mod may have written as UTF-8, UTF-16LE/BE
/// (with or without a BOM). Lossy: undecodable bytes become replacement
/// characters rather than an error.
fn decode_bytes(bytes: &[u8]) -> String
{
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE
    {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF
    {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.len() >= 4
        && bytes.iter().skip(1).step_by(2).filter(|byte| **byte == 0).count() * 2
            > bytes.len() / 2
    {
        // UTF-16LE without a BOM.
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    return String::from_utf8_lossy(bytes).to_string();
}

/// Decode a one-line value (a version id, a log snippet) and collapse control
/// characters, which are usually NUL bytes from a mis-detected encoding.
pub(crate) fn decode_text(bytes: &[u8]) -> String
{
    return decode_bytes(bytes)
        .chars()
        .filter(|character| !character.is_control())
        .collect::<String>()
        .trim()
        .to_string();
}

/// Decode a text file while keeping its line structure (`\r\n` becomes `\n`).
/// Other control characters are dropped. Used by conflict diffs, where line
/// boundaries are the whole point.
pub(crate) fn decode_text_keeping_lines(bytes: &[u8]) -> String
{
    let decoded = decode_bytes(bytes).replace("\r\n", "\n");
    return decoded
        .chars()
        .filter(|character| *character == '\n' || *character == '\t' || !character.is_control())
        .collect::<String>()
        .trim()
        .to_string();
}

pub(crate) fn read_text_any_encoding(path: &Path) -> String
{
    let Ok(bytes) = fs::read(path) else {
        return String::new();
    };
    return decode_text(&bytes);
}

pub(crate) fn read_text_keeping_lines(path: &Path) -> String
{
    let Ok(bytes) = fs::read(path) else {
        return String::new();
    };
    return decode_text_keeping_lines(&bytes);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn utf16le_with_bom_decodes()
    {
        let mut bytes = vec![0xFF, 0xFE];
        for unit in "build 42".encode_utf16()
        {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(decode_text(&bytes), "build 42");
    }

    #[test]
    fn utf8_and_bomless_utf16_are_decoded_and_trimmed()
    {
        assert_eq!(decode_text(b"  plain utf8 \n"), "plain utf8");
        let mut bytes = Vec::new();
        for unit in "uncontrolled build".encode_utf16()
        {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(decode_text(&bytes), "uncontrolled build");
    }

    #[test]
    fn line_keeping_decode_preserves_line_breaks()
    {
        assert_eq!(decode_text_keeping_lines(b"a\r\nb\nc"), "a\nb\nc");
    }
}
