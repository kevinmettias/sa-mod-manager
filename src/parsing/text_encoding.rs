// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// UTF-16 code units are two bytes; its BOM is one code unit.
const CODE_UNIT_BYTES: usize = 2;
const UTF16_BOM_BYTES: usize = 2;
/// UTF-32's BOM is one code point.
const UTF32_BOM_BYTES: usize = 4;
const UTF16LE_BOM_FIRST: u8 = 0xFF;
const UTF16LE_BOM_SECOND: u8 = 0xFE;
const UTF16BE_BOM_FIRST: u8 = 0xFE;
const UTF16BE_BOM_SECOND: u8 = 0xFF;

/// How many unrepresentable characters an encoding error names.
const UNSUPPORTED_SAMPLE_LIMIT: usize = 5;
/// Fixture values shared by the test modules: the encoded text under judgment
/// is what these name.
#[cfg(test)]
const SAMPLE_ENCODED_BYTES: [u8; 2] = [0xE7, 0xE3];
#[cfg(test)]
const SAMPLE_CAP_BYTES: u64 = 4096;
#[cfg(test)]
const SAMPLE_SMALL_CAP_BYTES: u64 = 4;
#[cfg(test)]
const SAMPLE_LCG_SEED: u64 = 7;
#[cfg(test)]
const SAMPLE_ITERATIONS: usize = 100;
#[cfg(test)]
const LCG_MULTIPLIER: u64 = 6364136223846793005;
#[cfg(test)]
const LCG_INCREMENT: u64 = 1442695040888963407;
#[cfg(test)]
const SAMPLE_MAX_LENGTH: u64 = 24;
#[cfg(test)]
const SAMPLE_BYTE_SHIFT: u32 = 33;

/// How a text file was encoded, so an edit can be written back the same way.
/// A game config that is UTF-16 must not silently become UTF-8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextEncoding
{
    Utf8,
    Utf16LeBom,
    Utf16BeBom,
    Utf16Le,
    /// Legacy Windows text (a mod readme saved by an editor in the system
    /// code page). Decoding it as UTF-8 would turn accented characters into
    /// replacement characters and corrupt any file name taken from it.
    Windows1252,
}

pub(crate) struct DecodedText
{
    pub(crate) text: String,
    pub(crate) encoding: TextEncoding,
}

/// Decode bytes the game or a mod may have written as UTF-8, UTF-16LE/BE
/// (with or without a BOM). Lossy: undecodable bytes become replacement
/// characters rather than an error. The returned encoding round-trips through
/// [`encode_text`].
pub(crate) fn decode_text_with_encoding(bytes: &[u8]) -> DecodedText
{
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if bytes.len() >= UTF16_BOM_BYTES
        && bytes[0] == UTF16LE_BOM_FIRST
        && bytes[1] == UTF16LE_BOM_SECOND
    {
        let units: Vec<u16> = bytes[UTF16_BOM_BYTES..]
            .as_chunks::<CODE_UNIT_BYTES>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        return DecodedText {
            text: String::from_utf16_lossy(&units),
            encoding: TextEncoding::Utf16LeBom,
        };
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if bytes.len() >= UTF16_BOM_BYTES
        && bytes[0] == UTF16BE_BOM_FIRST
        && bytes[1] == UTF16BE_BOM_SECOND
    {
        let units: Vec<u16> = bytes[UTF16_BOM_BYTES..]
            .as_chunks::<CODE_UNIT_BYTES>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes(*pair))
            .collect();
        return DecodedText {
            text: String::from_utf16_lossy(&units),
            encoding: TextEncoding::Utf16BeBom,
        };
    }
    if bytes.len() >= UTF32_BOM_BYTES
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        && bytes.iter().skip(1).step_by(CODE_UNIT_BYTES).filter(|byte| **byte == 0).count()
            * CODE_UNIT_BYTES
            > bytes.len() / CODE_UNIT_BYTES
    {
        // UTF-16LE without a BOM.
        let units: Vec<u16> = bytes
            .as_chunks::<CODE_UNIT_BYTES>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        return DecodedText {
            text: String::from_utf16_lossy(&units),
            encoding: TextEncoding::Utf16Le,
        };
    }
    if let Ok(text) = std::str::from_utf8(bytes)
    {
        return DecodedText { text: text.to_string(), encoding: TextEncoding::Utf8 };
    }
    let text: String = bytes
        .iter()
        .map(|byte| windows1252_character(*byte))
        .collect();
    return DecodedText { text, encoding: TextEncoding::Windows1252 };
}

/// CP1252 bytes 0x80-0x9F that are not Latin-1 control characters.
const WINDOWS_1252_SPECIAL: [(u8, char); 27] = [
    (0x80, '\u{20ac}'),
    (0x82, '\u{201a}'),
    (0x83, '\u{192}'),
    (0x84, '\u{201e}'),
    (0x85, '\u{2026}'),
    (0x86, '\u{2020}'),
    (0x87, '\u{2021}'),
    (0x88, '\u{2c6}'),
    (0x89, '\u{2030}'),
    (0x8a, '\u{160}'),
    (0x8b, '\u{2039}'),
    (0x8c, '\u{152}'),
    (0x8e, '\u{17d}'),
    (0x91, '\u{2018}'),
    (0x92, '\u{2019}'),
    (0x93, '\u{201c}'),
    (0x94, '\u{201d}'),
    (0x95, '\u{2022}'),
    (0x96, '\u{2013}'),
    (0x97, '\u{2014}'),
    (0x98, '\u{2dc}'),
    (0x99, '\u{2122}'),
    (0x9a, '\u{161}'),
    (0x9b, '\u{203a}'),
    (0x9c, '\u{153}'),
    (0x9e, '\u{17e}'),
    (0x9f, '\u{178}'),
];

fn windows1252_character(byte: u8) -> char
{
    for (code, character) in WINDOWS_1252_SPECIAL
    {
        if code == byte
        {
            return character;
        }
    }
    return char::from(byte);
}

/// Encode text in the given encoding. Lossy for Windows-1252: a character the
/// code page cannot represent becomes `?`. Code that writes a user-owned file
/// should use [`encode_text_strict`] so that loss is an error.
pub(crate) fn encode_text(text: &str, encoding: TextEncoding) -> Vec<u8>
{
    return match encoding
    {
        TextEncoding::Utf8 => text.as_bytes().to_vec(),
        TextEncoding::Utf16LeBom => {
            let mut bytes = vec![UTF16LE_BOM_FIRST, UTF16LE_BOM_SECOND];
            for unit in text.encode_utf16()
            {
                bytes.extend_from_slice(&unit.to_le_bytes());
            }
            bytes
        }
        TextEncoding::Utf16BeBom => {
            let mut bytes = vec![UTF16BE_BOM_FIRST, UTF16BE_BOM_SECOND];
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
        TextEncoding::Windows1252 =>
        {
            let mut bytes = Vec::with_capacity(text.len());
            for character in text.chars()
            {
                bytes.push(windows1252_byte(character).unwrap_or(b'?'));
            }
            bytes
        }
    };
}

/// Encode text for writing back to a user file. Unlike [`encode_text`], a
/// character the target code page cannot represent is an error instead of a
/// silent `?`, so a mix or patch cannot corrupt a value it was asked to write.
pub(crate) fn encode_text_strict(
    text: &str,
    encoding: TextEncoding,
) -> Result<Vec<u8>, String>
{
    if encoding != TextEncoding::Windows1252
    {
        return Ok(encode_text(text, encoding));
    }
    let mut bytes = Vec::with_capacity(text.len());
    let mut unsupported: Vec<char> = Vec::new();
    for character in text.chars()
    {
        match windows1252_byte(character)
        {
            Some(byte) => bytes.push(byte),
            None =>
            {
                if !unsupported.contains(&character)
                {
                    unsupported.push(character);
                }
            }
        }
    }
    if unsupported.is_empty()
    {
        return Ok(bytes);
    }
    let listed: String = unsupported
        .iter()
        .take(UNSUPPORTED_SAMPLE_LIMIT)
        .map(|character| format!("U+{:04X} `{character}`", u32::from(*character)))
        .collect::<Vec<_>>()
        .join(", ");
    return Err(format!(
        "Windows-1252 cannot represent {listed}; writing it would lose data"
    ));
}

/// Decode a one-line value (a version id, a log snippet) and collapse control
/// characters, which are usually NUL bytes from a mis-detected encoding.
pub(crate) fn decode_text(bytes: &[u8]) -> String
{
    let decoded = decode_text_with_encoding(bytes).text;
    return strip_utf8_bom(decoded)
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
    let decoded = decode_text_with_encoding(bytes).text;
    let decoded = strip_utf8_bom(decoded).replace("\r\n", "\n");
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

/// Read a text file with its detected encoding, refusing anything over `limit`
/// bytes before it reaches memory, and stripping a UTF-8 BOM. The encoding is
/// returned so an edit can be written back the way the file was stored; callers
/// that only inspect the text can ignore it.
pub(crate) fn read_text_any_encoding_capped(
    path: &Path,
    limit: u64,
) -> Result<(String, TextEncoding), AppError>
{
    use std::io::Read;
    let file = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .with_context(|| format!("read {}", path.display()))?;
    if bytes.len() as u64 > limit
    {
        return Err(AppError::Usage(format!(
            "{} is larger than the {limit}-byte limit for a text document; refusing to read it",
            path.display()
        )));
    }
    let decoded = decode_text_with_encoding(&bytes);
    let text = decoded.text;
    let encoding = decoded.encoding;
    return Ok((strip_utf8_bom(text), encoding));
}

pub(crate) fn read_text_keeping_lines(path: &Path) -> String
{
    let Ok(bytes) = fs::read(path) else {
        return String::new();
    };
    return decode_text_keeping_lines(&bytes);
}

fn windows1252_byte(character: char) -> Option<u8>
{
    let code = character as u32;
    if code <= u32::from(u8::MAX)
    {
        return Some(code as u8);
    }
    return WINDOWS_1252_SPECIAL
        .iter()
        .find(|(_, mapped)| *mapped == character)
        .map(|(byte, _)| *byte);
}

#[cfg(test)]
mod tests
{
    use super::*;


    #[test]
    fn a_utf8_bom_is_not_part_of_inspected_text_but_round_trips_on_write()
    {
        let bytes = b"\xef\xbb\xbf[SECTION]\nKey=1\n";
        assert_eq!(decode_text_keeping_lines(bytes), "[SECTION]\nKey=1\n");
        assert_eq!(decode_text(bytes), "[SECTION]Key=1", "control chars collapse");
        // The raw decoder keeps the mark so a patch writer can put it back.
        let decoded = decode_text_with_encoding(bytes);
        let raw = decoded.text;
        let encoding = decoded.encoding;
        assert!(raw.starts_with('\u{feff}'));
        assert_eq!(encode_text(&raw, encoding), bytes);
    }

    #[test]
    fn strict_encoding_refuses_a_character_the_code_page_cannot_hold()
    {
        assert_eq!(
            encode_text_strict("Animação", TextEncoding::Windows1252).expect("cp1252 text"),
            encode_text("Animação", TextEncoding::Windows1252)
        );
        let error = encode_text_strict("Key=Ω", TextEncoding::Windows1252)
            .expect_err("omega is not in cp1252");
        assert!(error.contains("U+03A9"), "{error}");
        assert!(
            encode_text_strict("Ω", TextEncoding::Utf8).is_ok(),
            "UTF-8 holds any character"
        );
    }

    #[test]
    fn a_capped_read_keeps_the_encoding_and_refuses_oversize_files()
    {
        let dir = std::env::temp_dir().join(format!(
            "sa-mod-manager-encoding-read-{}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create fixture");
        let path = dir.join("enbseries.ini");
        let mut bytes = b"[GENERAL]\r\nName=Animac".to_vec();
        bytes.extend_from_slice(&SAMPLE_ENCODED_BYTES);
        bytes.extend_from_slice(b"o\r\n");
        fs::write(&path, &bytes).expect("write fixture");
        let (text, encoding) =
            read_text_any_encoding_capped(&path, SAMPLE_CAP_BYTES).expect("read capped text");
        assert_eq!(encoding, TextEncoding::Windows1252);
        assert!(text.contains("Animacção"), "{text}");
        let error = read_text_any_encoding_capped(&path, SAMPLE_SMALL_CAP_BYTES).expect_err("over the cap");
        assert!(format!("{error}").contains("refusing to read"), "{error}");
        fs::remove_dir_all(&dir).expect("remove fixture");
    }

    #[test]
    fn utf16le_with_bom_decodes()
    {
        assert_eq!(decode_text(&utf16le_bom("build 42")), "build 42");
    }

    fn utf16le_bom(text: &str) -> Vec<u8>
    {
        return encode_text(text, TextEncoding::Utf16LeBom);
    }

    #[test]
    fn utf8_and_bomless_utf16_are_decoded_and_trimmed()
    {
        assert_eq!(decode_text(b"  plain utf8 \n"), "plain utf8");
        let bytes = encode_text("uncontrolled build", TextEncoding::Utf16Le);
        assert_eq!(decode_text(&bytes), "uncontrolled build");
    }

    #[test]
    fn a_legacy_windows_readme_keeps_its_accented_names()
    {
        let bytes = b"2-acordo de licen\xe7a.txt";
        let decoded_text = decode_text_with_encoding(bytes);
        let decoded = decoded_text.text;
        let encoding = decoded_text.encoding;
        assert_eq!(decoded, "2-acordo de licen\u{00e7}a.txt"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(encoding, TextEncoding::Windows1252);
        assert_eq!(
            encode_text(&decoded, encoding),
            bytes,
            "a patch writes the same code page back"
        );
    }

    #[test]
    fn every_non_nul_byte_sequence_round_trips_through_its_detected_encoding()
    {
        let mut state: u64 = SAMPLE_LCG_SEED;
        for _ in 0..SAMPLE_ITERATIONS
        {
            state = state
                .wrapping_mul(LCG_MULTIPLIER)
                .wrapping_add(LCG_INCREMENT);
            let length = 1 + (state % SAMPLE_MAX_LENGTH) as usize;
            let mut bytes = Vec::with_capacity(length);
            for _ in 0..length
            {
                state = state
                    .wrapping_mul(LCG_MULTIPLIER)
                    .wrapping_add(LCG_INCREMENT);
                let byte = (state >> SAMPLE_BYTE_SHIFT) as u8;
                // NUL bytes trip the BOM-less UTF-16 heuristic, which is a
                // different (and deliberately lossy) path.
                bytes.push(if byte == 0 { 1 } else { byte });
            }
            let decoded_text = decode_text_with_encoding(&bytes);
            let decoded = decoded_text.text;
            let encoding = decoded_text.encoding;
            assert_eq!(
                encode_text(&decoded, encoding),
                bytes,
                "bytes {bytes:?} decoded as {encoding:?}"
            );
        }
    }

    #[test]
    fn line_keeping_decode_preserves_line_breaks_and_trailing_newline()
    {
        assert_eq!(decode_text_keeping_lines(b"a\r\nb\nc\n"), "a\nb\nc\n");
    }


    #[test]
    fn encoding_round_trips()
    {
        for encoding in encoding_round_trips_cases()
        {
            let bytes = encode_text("line one\nline two\n", encoding);
            let decoded_text = decode_text_with_encoding(&bytes);
            let decoded = decoded_text.text;
            let detected = decoded_text.encoding;
            assert_eq!(detected, encoding);
            assert_eq!(decoded, "line one\nline two\n");
        }
    }

    /// Cases for `encoding_round_trips`, declared apart from the logic that reads them.
    fn encoding_round_trips_cases() -> Vec<TextEncoding>
    {
        return vec![ TextEncoding::Utf8, TextEncoding::Utf16LeBom, TextEncoding::Utf16BeBom, TextEncoding::Utf16Le,];
    }
}
