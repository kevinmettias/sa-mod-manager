//! Text in a Windows code page: zip entry names without the UTF-8 flag, and
//! documents an editor saved in a legacy code page.

/// `CP_OEMCP`: the system's OEM code page, the one DOS-era archivers wrote.
pub(crate) const OEM_CODE_PAGE: u32 = 1;

/// Decode a package document (a readme, install notes) to read it. Like
/// [`super::decode_text_with_encoding`], except that legacy bytes whose
/// letters come in Cyrillic words are read as Windows-1251, the code page
/// Russian modders' editors save in. Never used to write a file back: the
/// Windows-1252 reading is the one that restores every byte.
pub(crate) fn decode_document_text(bytes: &[u8]) -> String
{
    let decoded = super::decode_text_with_encoding(bytes);
    if decoded.encoding != super::TextEncoding::Windows1252 || !is_cyrillic_1251(bytes)
    {
        return decoded.text;
    }
    return decode_code_page(bytes, CYRILLIC_CODE_PAGE).unwrap_or(decoded.text);
}

/// Windows' code page for Cyrillic text.
const CYRILLIC_CODE_PAGE: u32 = 1251;

/// Whether legacy bytes are Russian text in Windows-1251: most of their high
/// bytes are letters (`А`-`я` at 0xC0-0xFF, `Ё`, `ё`) standing in runs of
/// three or more, as the letters of a Cyrillic word do. A Western
/// Windows-1252 text has an accented letter here and there between plain ones.
fn is_cyrillic_1251(bytes: &[u8]) -> bool
{
    let mut high = 0usize;
    let mut in_words = 0usize;
    let mut run = 0usize;
    // A trailing space ends the last run like any other.
    for byte in bytes.iter().copied().chain(std::iter::once(b' '))
    {
        if is_cyrillic_1251_letter(byte)
        {
            run = run.saturating_add(1);
            high = high.saturating_add(1);
            continue;
        }
        if run >= MIN_CYRILLIC_WORD
        {
            in_words = in_words.saturating_add(run);
        }
        run = 0;
        if !byte.is_ascii()
        {
            high = high.saturating_add(1);
        }
    }
    // The letters in words outnumber every other high byte.
    return in_words > 0 && in_words > high.saturating_sub(in_words);
}

/// The fewest letters counted as a Cyrillic word.
const MIN_CYRILLIC_WORD: usize = 3;

/// Whether a Windows-1251 byte is a Russian letter.
fn is_cyrillic_1251_letter(byte: u8) -> bool
{
    return byte >= CYRILLIC_1251_FIRST_LETTER || byte == CYRILLIC_1251_CAPITAL_YO || byte == CYRILLIC_1251_SMALL_YO;
}

/// `А`, the first of the 64 letters Windows-1251 puts at 0xC0-0xFF.
const CYRILLIC_1251_FIRST_LETTER: u8 = 0xC0;
/// `Ё` and `ё`, which stand apart from the rest of the alphabet.
const CYRILLIC_1251_CAPITAL_YO: u8 = 0xA8;
const CYRILLIC_1251_SMALL_YO: u8 = 0xB8;

/// `raw` decoded from Windows code page `code_page`; `None` when the bytes
/// are not valid in it.
#[cfg(windows)]
pub(crate) fn decode_code_page(raw: &[u8], code_page: u32) -> Option<String>
{
    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn MultiByteToWideChar(
            code_page: u32,
            flags: u32,
            source: *const u8,
            source_length: i32,
            wide: *mut u16,
            wide_length: i32,
        ) -> i32;
    }

    let length = i32::try_from(raw.len()).ok()?;
    if length == 0
    {
        return Some(String::new());
    }
    // SAFETY: `raw` is a live slice of `length` bytes; a null output buffer of length 0 asks only for the needed size, and a failure returns 0, which is checked.
    let needed = unsafe { MultiByteToWideChar(code_page, MB_ERR_INVALID_CHARS, raw.as_ptr(), length, std::ptr::null_mut(), 0) };
    let capacity = usize::try_from(needed).ok().filter(|capacity| *capacity > 0)?;
    let mut wide = vec![0u16; capacity];
    // SAFETY: `wide` is a live buffer of exactly `needed` u16s, the size the first call reported for the same input; a failure returns 0, which is checked.
    let written = unsafe { MultiByteToWideChar(code_page, MB_ERR_INVALID_CHARS, raw.as_ptr(), length, wide.as_mut_ptr(), needed) };
    let written = usize::try_from(written).ok().filter(|written| *written > 0)?;
    wide.truncate(written);
    return String::from_utf16(&wide).ok();
}

/// Off Windows there is no code page converter to call; callers keep their
/// own reading.
#[cfg(not(windows))]
pub(crate) fn decode_code_page(_raw: &[u8], _code_page: u32) -> Option<String>
{
    return None;
}

/// `MB_ERR_INVALID_CHARS`: fail on a byte the code page does not define.
#[cfg(windows)]
const MB_ERR_INVALID_CHARS: u32 = 0x8;

#[cfg(test)]
mod tests
{
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_name_in_a_code_page_decodes_by_that_code_page()
    {
        // A Russian archiver writes `Машина` in its OEM code page, 866.
        // Explorer and 7-Zip read such a name by the system's OEM code page;
        // this is the conversion they use.
        assert_eq!(decode_code_page(&MACHINE_IN_CP866, CYRILLIC_OEM_CODE_PAGE).as_deref(), Some("Машина"));
    }

    /// Windows' code page for Cyrillic DOS text (OEM on Russian systems).
    #[cfg(windows)]
    const CYRILLIC_OEM_CODE_PAGE: u32 = 866;
    /// `Машина` as a Russian archiver writes it, in code page 866.
    #[cfg(windows)]
    const MACHINE_IN_CP866: [u8; 6] = [0x8c, 0xa0, 0xe8, 0xa8, 0xad, 0xa0];
}
