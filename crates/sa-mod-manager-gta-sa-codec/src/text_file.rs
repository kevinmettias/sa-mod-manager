//! The game's text file (`text/american.gxt`): what each text key says.
//!
//! `u16` 4, `u16` 8 (bits of a character), `TABL`, the size of a list of
//! tables and their entries (name in 8 bytes, `u32` offset). The first table,
//! `MAIN`, holds the names of places: `TKEY`, its size and pairs of `u32`
//! offset and `u32` key, then `TDAT`, its size and the texts, each ended by a
//! zero. A key is the CRC-32 of its name in capitals without the last
//! inversion.

use crate::{CodecError, read_u16, read_u32};
use std::collections::BTreeMap;

pub(crate) const TEXT_FILE: &str = "text/american.gxt";
const VERSION: u16 = 4;
const CHARACTER_BITS: u16 = 8;
const TABLES: &[u8] = b"TABL";
const KEYS: &[u8] = b"TKEY";
const TEXTS: &[u8] = b"TDAT";
/// Where the entry of the first table keeps its offset.
const FIRST_TABLE: usize = 0x14;
/// A tag and a size stand before each section's content.
const SECTION_HEAD: usize = 8;
const KEY_BYTES: usize = 8;

pub(crate) struct TextFile<'a>
{
    offsets: BTreeMap<u32, usize>,
    texts: &'a [u8],
}

impl<'a> TextFile<'a>
{
    pub(crate) fn read(bytes: &'a [u8]) -> Result<Self, CodecError>
    {
        return Self::parse(bytes).ok_or_else(|| {
            return CodecError::new(format!("`{TEXT_FILE}` is not a San Andreas text file"));
        });
    }

    fn parse(bytes: &'a [u8]) -> Option<Self>
    {
        let is_known = read_u16(bytes, 0)? == VERSION
            && read_u16(bytes, 2)? == CHARACTER_BITS
            && bytes.get(4..8)? == TABLES;
        if !is_known
        {
            return None;
        }
        let table = usize::try_from(read_u32(bytes, FIRST_TABLE)?).ok()?;
        let keys = section(bytes, table, KEYS)?;
        let texts = section(bytes, table.checked_add(SECTION_HEAD)?.checked_add(keys.len())?, TEXTS)?;
        let mut offsets = BTreeMap::new();
        for entry in keys.chunks_exact(KEY_BYTES)
        {
            offsets.insert(read_u32(entry, 4)?, usize::try_from(read_u32(entry, 0)?).ok()?);
        }
        return Some(Self { offsets, texts });
    }

    /// What the game shows for a text key.
    pub(crate) fn text(&self, key: &str) -> Option<String>
    {
        let rest = self.texts.get(*self.offsets.get(&key_hash(key))?..)?;
        let text = rest.split(|byte| return *byte == 0).next()?;
        return Some(String::from_utf8_lossy(text).into_owned());
    }
}

/// The content of the section with this tag at `start`.
fn section<'a>(bytes: &'a [u8], start: usize, tag: &[u8]) -> Option<&'a [u8]>
{
    let content = start.checked_add(SECTION_HEAD)?;
    if bytes.get(start..start.checked_add(tag.len())?)? != tag
    {
        return None;
    }
    let size = usize::try_from(read_u32(bytes, start.checked_add(tag.len())?)?).ok()?;
    return bytes.get(content..content.checked_add(size)?);
}

pub(crate) fn key_hash(key: &str) -> u32
{
    const POLYNOMIAL: u32 = 0xEDB8_8320;
    let mut hash = u32::MAX;
    for byte in key.bytes()
    {
        hash ^= u32::from(byte.to_ascii_uppercase());
        for _ in 0..u8::BITS
        {
            let is_odd = hash & 1 == 1;
            hash >>= 1;
            if is_odd
            {
                hash ^= POLYNOMIAL;
            }
        }
    }
    return hash;
}

#[cfg(test)]
pub(crate) mod made_up
{
    use super::key_hash;

    /// A text file with the texts of its first table and an empty second one.
    pub(crate) fn text_file(texts: &[(&str, &str)]) -> Vec<u8>
    {
        let size = |bytes: &[u8]| return u32::try_from(bytes.len()).expect("a small section").to_le_bytes();
        let mut data = Vec::new();
        let mut keys = Vec::new();
        for (key, text) in texts
        {
            keys.push([size(&data), key_hash(key).to_le_bytes()].concat());
            data.extend([text.as_bytes(), &[0]].concat());
        }
        let keys = keys.concat();
        let head = [4u16.to_le_bytes(), 8u16.to_le_bytes()].concat();
        let table = |name: &[u8; 8], offset: u32| return [name.as_slice(), &offset.to_le_bytes()].concat();
        let tables = [table(b"MAIN\0\0\0\0", 36), table(b"OTHER\0\0\0", 9999)].concat();
        return [
            head,
            [b"TABL".as_slice(), &size(&tables)].concat(),
            tables,
            [b"TKEY".as_slice(), &size(&keys)].concat(),
            keys,
            [b"TDAT".as_slice(), &size(&data)].concat(),
            data,
        ]
        .concat();
    }
}
