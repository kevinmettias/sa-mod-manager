use crate::prelude::*;

/// How a text file was encoded, so an edit can be written back the same way.
/// A game config that is UTF-16 must not silently become UTF-8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextEncoding
{
    Utf8,
    Utf16LeBom,
    Utf16BeBom,
    Utf16Le,
}

/// Decode bytes the game or a mod may have written as UTF-8, UTF-16LE/BE
/// (with or without a BOM). Lossy: undecodable bytes become replacement
/// characters rather than an error. The returned encoding round-trips through
/// [`encode_text`].
pub(crate) fn decode_text_with_encoding(bytes: &[u8]) -> (String, TextEncoding)
{
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE
    {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        return (String::from_utf16_lossy(&units), TextEncoding::Utf16LeBom);
    }
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF
    {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        return (String::from_utf16_lossy(&units), TextEncoding::Utf16BeBom);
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
        return (String::from_utf16_lossy(&units), TextEncoding::Utf16Le);
    }
    return (
        String::from_utf8_lossy(bytes).to_string(),
        TextEncoding::Utf8,
    );
}

pub(crate) fn encode_text(text: &str, encoding: TextEncoding) -> Vec<u8>
{
    return match encoding
    {
        TextEncoding::Utf8 => text.as_bytes().to_vec(),
        TextEncoding::Utf16LeBom => {
            let mut bytes = vec![0xFF, 0xFE];
            for unit in text.encode_utf16()
            {
                bytes.extend_from_slice(&unit.to_le_bytes());
            }
            bytes
        }
        TextEncoding::Utf16BeBom => {
            let mut bytes = vec![0xFE, 0xFF];
            for unit in text.encode_utf16()
            {
                bytes.extend_from_slice(&unit.to_be_bytes());
            }
            bytes
        }
        TextEncoding::Utf16Le => {
            let mut bytes = Vec::new();
            for unit in text.encode_utf16()
            {
                bytes.extend_from_slice(&unit.to_le_bytes());
            }
            bytes
        }
    };
}

/// Decode a one-line value (a version id, a log snippet) and collapse control
/// characters, which are usually NUL bytes from a mis-detected encoding.
pub(crate) fn decode_text(bytes: &[u8]) -> String
{
    let (decoded, _) = decode_text_with_encoding(bytes);
    return decoded
        .chars()
        .filter(|character| !character.is_control())
        .collect::<String>()
        .trim()
        .to_string();
}

/// Decode a text file while keeping its line structure (`\r\n` becomes `\n`)
/// and its trailing newline. Other control characters are dropped. Used by
/// conflict diffs and by line patching, where line boundaries are the point.
pub(crate) fn decode_text_keeping_lines(bytes: &[u8]) -> String
{
    let (decoded, _) = decode_text_with_encoding(bytes);
    let decoded = decoded.replace("\r\n", "\n");
    return decoded
        .chars()
        .filter(|character| *character == '\n' || *character == '\t' || !character.is_control())
        .collect::<String>();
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

    fn utf16le_bom(text: &str) -> Vec<u8>
    {
        encode_text(text, TextEncoding::Utf16LeBom)
    }

    #[test]
    fn utf16le_with_bom_decodes()
    {
        assert_eq!(decode_text(&utf16le_bom("build 42")), "build 42");
    }

    #[test]
    fn utf8_and_bomless_utf16_are_decoded_and_trimmed()
    {
        assert_eq!(decode_text(b"  plain utf8 \n"), "plain utf8");
        let bytes = encode_text("uncontrolled build", TextEncoding::Utf16Le);
        assert_eq!(decode_text(&bytes), "uncontrolled build");
    }

    #[test]
    fn line_keeping_decode_preserves_line_breaks_and_trailing_newline()
    {
        assert_eq!(decode_text_keeping_lines(b"a\r\nb\nc\n"), "a\nb\nc\n");
    }

    #[test]
    fn encoding_round_trips()
    {
        for encoding in [
            TextEncoding::Utf8,
            TextEncoding::Utf16LeBom,
            TextEncoding::Utf16BeBom,
            TextEncoding::Utf16Le,
        ]
        {
            let bytes = encode_text("line one\nline two\n", encoding);
            let (decoded, detected) = decode_text_with_encoding(&bytes);
            assert_eq!(detected, encoding);
            assert_eq!(decoded, "line one\nline two\n");
        }
    }
}
