//! The text the game shows, from one of its `.gxt` files.
//!
//! The file starts with `u16` version 4 and `u16` 16 (the bits of a character).
//! Blocks follow, each a four-letter name and a `u32` size. `TABL` lists the
//! tables: eight letters and where the table is. A table other than `MAIN`
//! starts with its name again. Then come `TKEY`, pairs of a text's place and the
//! hash of its label, and `TDAT`, the texts in UTF-16.

use std::collections::BTreeMap;

use crate::{CodecError, FileSource, read_u16, read_u32, text_until_nul, to_usize};

const VERSION: u16 = 4;
const CHARACTER_BITS: u16 = 16;
const HEADER_BYTES: usize = 4;
const BLOCK_HEADER_BYTES: usize = 8;
const TABLE_NAME_BYTES: usize = 8;
const TABLE_ENTRY_BYTES: usize = 12;
const KEY_BYTES: usize = 8;

/// One table of texts, by the hash of their labels.
pub(super) struct TextTable
{
    places: BTreeMap<u32, u32>,
    texts: Vec<u8>,
}

impl TextTable
{
    /// Read the table `name` of the text file at `path`.
    pub(super) fn open<S: FileSource>(
        source: &S,
        path: &str,
        name: &str,
    ) -> Result<Self, CodecError>
    {
        return Self::read(source, path, name)
            .map_err(|reason| return reason.within(&format!("read the texts of `{path}`")));
    }

    fn read<S: FileSource>(source: &S, path: &str, name: &str) -> Result<Self, CodecError>
    {
        let header = source.read_range(path, 0, HEADER_BYTES)?;
        if read_u16(&header, 0) != Some(VERSION) || read_u16(&header, 2) != Some(CHARACTER_BITS)
        {
            return Err(CodecError::new("it is no text file of version 4 with 16-bit characters"));
        }
        let tables = block(source, path, HEADER_BYTES, *b"TABL")?;
        let start = tables
            .chunks_exact(TABLE_ENTRY_BYTES)
            .find(|entry| {
                return text_until_nul(entry.get(..TABLE_NAME_BYTES).unwrap_or(&[])) == name;
            })
            .and_then(|entry| return read_u32(entry, TABLE_NAME_BYTES))
            .ok_or_else(|| return CodecError::new(format!("it has no table `{name}`")))?;
        let mut start = to_usize(start)?;
        let named = source.read_range(path, position(start)?, TABLE_NAME_BYTES)?;
        if text_until_nul(&named) == name
        {
            start = start.saturating_add(TABLE_NAME_BYTES);
        }
        let keys = block(source, path, start, *b"TKEY")?;
        let places = keys
            .chunks_exact(KEY_BYTES)
            .filter_map(|key| return Some((read_u32(key, 4)?, read_u32(key, 0)?)))
            .collect();
        let after = start.saturating_add(BLOCK_HEADER_BYTES).saturating_add(keys.len());
        return Ok(Self { places, texts: block(source, path, after, *b"TDAT")? });
    }

    /// The text under a label; none when the table lacks it or it is empty.
    pub(super) fn text(&self, label: &str) -> Option<String>
    {
        let place = usize::try_from(*self.places.get(&label_hash(label))?).ok()?;
        let characters: Vec<u16> = self
            .texts
            .get(place..)?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|character| return u16::from_le_bytes(*character))
            .take_while(|character| return *character != 0)
            .collect();
        let text = String::from_utf16_lossy(&characters).trim().to_string();
        return Some(text).filter(|text| return !text.is_empty());
    }
}

/// The contents of the block at `start`, which must have the name `tag`.
fn block<S: FileSource>(
    source: &S,
    path: &str,
    start: usize,
    tag: [u8; 4],
) -> Result<Vec<u8>, CodecError>
{
    let header = source.read_range(path, position(start)?, BLOCK_HEADER_BYTES)?;
    let size = read_u32(&header, tag.len()).filter(|_| return header.starts_with(&tag));
    let size = size.ok_or_else(|| {
        return CodecError::new(format!("the block `{}` is missing", text_until_nul(&tag)));
    })?;
    let contents = position(start.saturating_add(BLOCK_HEADER_BYTES))?;
    return Ok(source.read_range(path, contents, to_usize(size)?)?);
}

fn position(offset: usize) -> Result<u64, CodecError>
{
    return u64::try_from(offset).map_err(|_| return CodecError::new("a place is too large"));
}

/// The game's hash of a label: Bob Jenkins' one-at-a-time hash of the small
/// letters.
pub(super) fn label_hash(label: &str) -> u32
{
    let mut hash = 0_u32;
    for byte in label.bytes()
    {
        hash = hash.wrapping_add(u32::from(byte.to_ascii_lowercase()));
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 6;
    }
    hash = hash.wrapping_add(hash << 3);
    hash ^= hash >> 11;
    return hash.wrapping_add(hash << 15);
}
