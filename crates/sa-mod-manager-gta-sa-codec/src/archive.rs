//! The game's main archive, `models/gta3.img`: a list of files by name, each
//! in whole sectors. It is close to a gigabyte, so only the parts that are asked
//! for are read.

use crate::{CodecError, read_u16, read_u32};

/// The archive, from the game's folder.
pub const MAIN_ARCHIVE: &str = "models/gta3.img";
/// The archive of what stands in the interiors, in the same format.
pub(crate) const INTERIOR_ARCHIVE: &str = "models/gta_int.img";

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 32;
const NAME_OFFSET: usize = 8;
const SECTOR_BYTES: usize = 2048;
const MAX_DIRECTORY_BYTES: usize = 64 * 1024 * 1024;

/// Reads exactly the asked bytes of [`MAIN_ARCHIVE`]; `None` when they are not
/// there.
pub type ReadArchive<'a> = &'a dyn Fn(u64, usize) -> Option<Vec<u8>>;
/// The same for the archive with this path.
pub type ReadArchives<'a> = &'a dyn Fn(&str, u64, usize) -> Option<Vec<u8>>;

/// Where one file lies in the archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry
{
    pub(crate) name: String,
    pub(crate) offset: u64,
    pub(crate) length: usize,
}

/// Every file of [`MAIN_ARCHIVE`] whose name `is_wanted` lets through.
pub(crate) fn entries(read: ReadArchive<'_>, is_wanted: impl Fn(&str) -> bool) -> Result<Vec<Entry>, CodecError>
{
    return entries_of(MAIN_ARCHIVE, read, is_wanted);
}

/// The same for the archive with this path.
pub(crate) fn entries_of(archive: &str, read: ReadArchive<'_>, is_wanted: impl Fn(&str) -> bool) -> Result<Vec<Entry>, CodecError>
{
    let header = read(0, HEADER_BYTES)
        .ok_or_else(|| return CodecError::new(format!("`{archive}` has no header")))?;
    if header.get(..4) != Some(b"VER2".as_slice())
    {
        return Err(CodecError::new(format!("`{archive}` is not a VER2 archive")));
    }
    let directory_bytes = read_u32(&header, 4)
        .and_then(|entries| return usize::try_from(entries).ok())
        .and_then(|entries| return entries.checked_mul(ENTRY_BYTES))
        .filter(|bytes| return *bytes <= MAX_DIRECTORY_BYTES)
        .ok_or_else(|| {
            return CodecError::new(format!("`{archive}` has an oversized directory"));
        })?;
    let directory = read(HEADER_BYTES as u64, directory_bytes).ok_or_else(|| {
        return CodecError::new(format!("the directory of `{archive}` is cut short"));
    })?;
    let mut found = Vec::new();
    for record in directory.as_chunks::<ENTRY_BYTES>().0
    {
        let name_bytes = record.get(NAME_OFFSET..).unwrap_or(&[]);
        let name = name_bytes.split(|byte| return *byte == 0).next().unwrap_or(&[]);
        let name = String::from_utf8_lossy(name);
        if is_wanted(&name)
        {
            found.push(Entry {
                name: name.into_owned(),
                offset: u64::from(read_u32(record, 0).unwrap_or(0)).saturating_mul(SECTOR_BYTES as u64),
                length: usize::from(read_u16(record, 4).unwrap_or(0)).saturating_mul(SECTOR_BYTES),
            });
        }
    }
    return Ok(found);
}
