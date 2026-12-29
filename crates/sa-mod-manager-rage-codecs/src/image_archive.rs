//! IMG v3 archives: a header, an entry table and 2048-byte sectors. The header
//! and the table are encrypted in some of the files the game ships.

use std::borrow::Borrow;
use std::collections::BTreeMap;

use crate::archive_cipher::ArchiveCipher;
use crate::{CodecError, FileSource, read_u16, read_u32, text_until_nul, to_usize};

pub(crate) const MAGIC: u32 = 0xA94E_2A52;
pub(crate) const VERSION: u32 = 3;
const HEADER_BYTES: usize = 20;
pub(crate) const ENTRY_BYTES: usize = 16;
pub(crate) const SECTOR_BYTES: u64 = 2048;
/// Set in an entry's flags when it is a resource; its first field then repeats
/// the resource flags instead of the byte length.
pub(crate) const RESOURCE_ENTRY: u16 = 0x2000;
/// The unused bytes at the end of a resource's last sector.
const PADDING_MASK: u16 = 0x07FF;
/// Larger than any entry table a game or a mod ships.
const MAX_TABLE_BYTES: usize = 16 * 1024 * 1024;

/// Where one archived file lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryRange
{
    pub offset: u64,
    pub length: u64,
}

/// An archive's entries by lowercase name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageArchive
{
    entries: BTreeMap<String, EntryRange>,
}

impl ImageArchive
{
    /// Read the entry table. `cipher` supplies the archive cipher and is called
    /// only for an encrypted archive.
    pub fn open<S, F, C>(source: &S, path: &str, cipher: F) -> Result<Self, CodecError>
    where
        S: FileSource,
        F: FnOnce() -> Result<C, CodecError>,
        C: Borrow<ArchiveCipher>,
    {
        return read_archive(source, path, cipher)
            .map_err(|err| err.within(&format!("read archive `{path}`")));
    }

    /// Every file of the archive with its name in lowercase.
    pub fn entries(&self) -> impl Iterator<Item = (&str, EntryRange)>
    {
        return self.entries.iter().map(|(name, range)| return (name.as_str(), *range));
    }

    #[must_use]
    pub fn entry(&self, name: &str) -> Option<EntryRange>
    {
        return self.entries.get(&name.to_ascii_lowercase()).copied();
    }

    /// Read one whole entry.
    pub fn read_entry<S: FileSource>(
        &self,
        source: &S,
        path: &str,
        name: &str,
    ) -> Result<Vec<u8>, CodecError>
    {
        let range = self
            .entry(name)
            .ok_or_else(|| CodecError::new(format!("`{path}` has no `{name}`")))?;
        let length = usize::try_from(range.length)
            .map_err(|_| CodecError::new(format!("`{name}` in `{path}` is too large")))?;
        return Ok(source.read_range(path, range.offset, length)?);
    }
}

fn read_archive<S, F, C>(source: &S, path: &str, cipher: F) -> Result<ImageArchive, CodecError>
where
    S: FileSource,
    F: FnOnce() -> Result<C, CodecError>,
    C: Borrow<ArchiveCipher>,
{
    let file_len = source
        .file_len(path)?
        .ok_or_else(|| CodecError::new("the file is missing"))?;
    let mut header = source.read_range(path, 0, HEADER_BYTES)?;
    let cipher = if read_u32(&header, 0) == Some(MAGIC)
    {
        None
    }
    else
    {
        let cipher = cipher()?;
        cipher.borrow().decrypt(&mut header);
        Some(cipher)
    };
    let field = |offset: usize| {
        return read_u32(&header, offset).ok_or_else(|| CodecError::new("truncated header"));
    };
    if field(0)? != MAGIC
    {
        return Err(CodecError::new("the header is not an IMG v3 header"));
    }
    if field(4)? != VERSION
    {
        return Err(CodecError::new(format!("unsupported IMG version {}", field(4)?)));
    }
    let count = to_usize(field(8)?)?;
    let table_bytes = to_usize(field(12)?)?;
    let entry_bytes = usize::from(read_u16(&header, 16).unwrap_or(0));
    if entry_bytes != ENTRY_BYTES || table_bytes > MAX_TABLE_BYTES
    {
        return Err(CodecError::new("unsupported entry table"));
    }
    let records_bytes = count.saturating_mul(ENTRY_BYTES);
    let table_offset = u64::try_from(HEADER_BYTES).unwrap_or(0);
    let mut table = source.read_range(path, table_offset, table_bytes)?;
    if let Some(cipher) = &cipher
    {
        cipher.borrow().decrypt(&mut table);
    }
    let (records, names) = table.split_at_checked(records_bytes).ok_or_else(|| {
        return CodecError::new(format!("{count} entries do not fit the entry table"));
    })?;
    let mut entries = BTreeMap::new();
    for (record, name) in records
        .chunks_exact(ENTRY_BYTES)
        .zip(names.split(|byte| *byte == 0))
    {
        let name = text_until_nul(name).to_ascii_lowercase();
        let range = entry_range(record)
            .filter(|range| {
                return range
                    .offset
                    .checked_add(range.length)
                    .is_some_and(|end| end <= file_len);
            })
            .ok_or_else(|| {
                return CodecError::new(format!("entry `{name}` lies outside the archive"));
            })?;
        entries.insert(name, range);
    }
    if entries.len() != count
    {
        return Err(CodecError::new(format!(
            "the table names {} files, expected {count}",
            entries.len()
        )));
    }
    return Ok(ImageArchive { entries });
}

fn entry_range(record: &[u8]) -> Option<EntryRange>
{
    let offset = u64::from(read_u32(record, 8)?).checked_mul(SECTOR_BYTES)?;
    let sectors = u64::from(read_u16(record, 12)?);
    let flags = read_u16(record, 14)?;
    let length = if flags & RESOURCE_ENTRY == 0
    {
        u64::from(read_u32(record, 0)?)
    }
    else
    {
        sectors
            .checked_mul(SECTOR_BYTES)?
            .checked_sub(u64::from(flags & PADDING_MASK))?
    };
    return Some(EntryRange { offset, length });
}
