//! Planning an archive with several entries written anew, in one rewrite.

use crate::directory::{DirectoryEntry, read_directory};
use crate::error::ImgError as AppError;
use crate::layout::{
    ENTRY_ARCHIVE_AT, ENTRY_BYTES, ENTRY_NAME_AT, ENTRY_STREAMING_AT, HEADER_BYTES, NAME_BYTES,
    SECTOR_BYTES, U32_BYTES, VER2_MAGIC, directory_padding,
};
use crate::prelude::*;
use std::collections::BTreeMap;

/// A file that takes an entry's place, or becomes a new entry of that name.
#[derive(Clone, Copy, Debug)]
pub struct EntryFile<'a>
{
    pub entry: &'a str,
    pub bytes: u64,
}

/// One range of the new archive, after its prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditSegment
{
    /// Copied from the archive as it is.
    Source { offset: u64, length: u64 },
    /// All of one file, named by its place in the request.
    File { file: usize, length: u64 },
    Zero { length: u64 },
}

/// What one file did to the archive's entries.
#[derive(Clone, Debug)]
pub struct EditedEntry
{
    /// The entry's name as the archive spells it.
    pub name: String,
    pub sectors: u16,
    /// Whether the entry existed, rather than being added.
    pub replaced: bool,
}

/// The archive with several entries written anew: `prefix`, then each segment.
#[derive(Clone, Debug)]
pub struct EditPlan
{
    pub prefix: Vec<u8>,
    pub segments: Vec<EditSegment>,
    /// One for each file, in the request's order.
    pub edited: Vec<EditedEntry>,
}

/// The new archive's directory and data, while they are laid out in order.
struct ArchiveLayout
{
    directory: Vec<u8>,
    segments: Vec<EditSegment>,
    next_sector: u64,
    /// The sector the first entry starts at, after the directory.
    data_start: u64,
    /// How many entries the new archive has.
    count: usize,
}

impl ArchiveLayout
{
    fn for_entries(count: usize) -> Result<Self, AppError>
    {
        let directory_bytes = count
            .checked_mul(ENTRY_BYTES)
            .and_then(|table| return table.checked_add(HEADER_BYTES))
            .ok_or_else(|| return AppError::Usage("IMG directory size overflow".to_string()))?;
        let data_start = (directory_bytes as u64).div_ceil(SECTOR_BYTES);
        return Ok(Self {
            directory: Vec::with_capacity(directory_bytes),
            segments: Vec::with_capacity(count),
            next_sector: data_start,
            data_start,
            count,
        });
    }

    /// The archive laid out: its header and directory, then the data.
    fn finish(self, edited: Vec<EditedEntry>) -> Result<EditPlan, AppError>
    {
        let entries = u32::try_from(self.count)
            .map_err(|err| return AppError::Usage(format!("derived IMG entry count exceeds 32 bits: {err}")))?;
        let padding_bytes = directory_padding(self.data_start, self.directory.len())
            .ok_or_else(|| return AppError::Usage("derived IMG size overflow".to_string()))?;
        let mut prefix = Vec::new();
        prefix.extend_from_slice(VER2_MAGIC);
        prefix.extend_from_slice(&entries.to_le_bytes());
        prefix.extend_from_slice(&self.directory);
        prefix.resize(prefix.len().saturating_add(usize::try_from(padding_bytes).unwrap_or(0)), 0);
        return Ok(EditPlan { prefix, segments: self.segments, edited });
    }

    /// An entry of the old archive, as it is.
    fn keep(&mut self, entry: &DirectoryEntry) -> Result<(), AppError>
    {
        self.add(entry.raw, entry.sectors())?;
        self.segments.push(EditSegment::Source { offset: entry.data_offset(), length: entry.bytes() });
        return Ok(());
    }

    /// Give the next sectors to an entry whose directory record is `raw`.
    fn add(&mut self, mut raw: [u8; ENTRY_BYTES], sectors: u64) -> Result<(), AppError>
    {
        let offset = u32::try_from(self.next_sector).map_err(|err| {
            return AppError::Usage(format!(
                "derived IMG would exceed the 32-bit sector address space: {err}"
            ));
        })?;
        self.next_sector = self
            .next_sector
            .checked_add(sectors)
            .ok_or_else(|| return AppError::Usage("derived IMG size overflow".to_string()))?;
        raw[..U32_BYTES].copy_from_slice(&offset.to_le_bytes());
        self.directory.extend_from_slice(&raw);
        return Ok(());
    }

    /// One file and the zeroes that fill its last sector.
    fn add_file(&mut self, file: usize, bytes: u64, sectors: u16)
    {
        self.segments.push(EditSegment::File { file, length: bytes });
        let whole = u64::from(sectors).saturating_mul(SECTOR_BYTES);
        self.segments.push(EditSegment::Zero { length: whole.saturating_sub(bytes) });
    }
}

/// The directory record of a new entry.
fn new_record(name: &str, sectors: u16) -> Result<[u8; ENTRY_BYTES], AppError>
{
    let mut raw = [0u8; ENTRY_BYTES];
    // The game's own archives keep the size in the first field and leave the
    // second at zero, for every entry.
    raw[ENTRY_STREAMING_AT..ENTRY_ARCHIVE_AT].copy_from_slice(&sectors.to_le_bytes());
    raw.get_mut(ENTRY_NAME_AT..)
        .and_then(|field| return field.get_mut(..name.len()))
        .ok_or_else(|| {
            return AppError::Usage(format!("IMG entry name {name:?} does not fit the directory field"));
        })?
        .copy_from_slice(name.as_bytes());
    return Ok(raw);
}

/// The directory record of an entry whose file is replaced: the size goes into
/// the field that held it.
fn resized_record(entry: &DirectoryEntry, sectors: u16) -> [u8; ENTRY_BYTES]
{
    let (streaming, archive) = if entry.archive_sectors == 0 { (sectors, 0) } else { (0, sectors) };
    let mut raw = entry.raw;
    raw[ENTRY_STREAMING_AT..ENTRY_ARCHIVE_AT].copy_from_slice(&streaming.to_le_bytes());
    raw[ENTRY_ARCHIVE_AT..ENTRY_NAME_AT].copy_from_slice(&archive.to_le_bytes());
    return raw;
}

fn sectors_of(bytes: u64) -> Result<u16, AppError>
{
    if bytes == 0
    {
        return Err(AppError::Usage("IMG replacement payload is empty".to_string()));
    }
    let sectors = bytes.div_ceil(SECTOR_BYTES);
    return u16::try_from(sectors).map_err(|err| {
        return AppError::Usage(format!(
            "IMG replacement payload is {sectors} sectors, above the 65535-sector entry limit: {err}"
        ));
    });
}

/// How to write the archive with these files as entries, all in one rewrite.
/// An entry the archive has is replaced where it stands in the directory; new
/// ones follow in the order given.
///
/// # Errors
/// When the archive is damaged, a file cannot be an entry, or two files are
/// for one entry.
pub fn plan_edits(source: &Path, files: &[EntryFile<'_>]) -> Result<EditPlan, AppError>
{
    let (_, entries) = read_directory(source)?;
    let mut known: BTreeMap<String, Vec<&DirectoryEntry>> = BTreeMap::new();
    for entry in &entries
    {
        known.entry(entry.name.to_ascii_lowercase()).or_default().push(entry);
    }
    let mut asked_for: BTreeMap<String, (usize, u64, u16)> = BTreeMap::new();
    let mut edited = Vec::with_capacity(files.len());
    for (index, file) in files.iter().enumerate()
    {
        let key = file.entry.to_ascii_lowercase();
        let existing = match known.get(&key).map(Vec::as_slice)
        {
            None | Some([]) => None,
            Some([entry]) => Some(*entry),
            Some(_) =>
            {
                return Err(AppError::Usage(format!(
                    "IMG directory contains more than one entry named `{}`; refusing an ambiguous transform",
                    file.entry
                )));
            }
        };
        if existing.is_none()
        {
            validate_new_name(file.entry)?;
        }
        let sectors = sectors_of(file.bytes)?;
        if asked_for.insert(key, (index, file.bytes, sectors)).is_some()
        {
            return Err(AppError::Usage(format!(
                "IMG entry `{}` is replaced twice in one request",
                file.entry
            )));
        }
        edited.push(EditedEntry {
            name: existing.map_or(file.entry, |entry| return entry.name.as_str()).to_string(),
            sectors,
            replaced: existing.is_some(),
        });
    }
    let added = edited.iter().filter(|entry| return !entry.replaced).count();
    let count = entries.len().saturating_add(added);
    let mut layout = ArchiveLayout::for_entries(count)?;
    for entry in &entries
    {
        if let Some(&(file, bytes, sectors)) = asked_for.get(&entry.name.to_ascii_lowercase())
        {
            layout.add(resized_record(entry, sectors), u64::from(sectors))?;
            layout.add_file(file, bytes, sectors);
            continue;
        }
        layout.keep(entry)?;
    }
    for (index, (file, entry)) in files.iter().zip(&edited).enumerate()
    {
        if !entry.replaced
        {
            layout.add(new_record(&entry.name, entry.sectors)?, u64::from(entry.sectors))?;
            layout.add_file(index, file.bytes, entry.sectors);
        }
    }
    return layout.finish(edited);
}

/// How to write the archive without the entry called `name`.
///
/// # Errors
/// When the archive is damaged, or does not hold exactly one entry of that name.
pub fn plan_without(source: &Path, name: &str) -> Result<EditPlan, AppError>
{
    let (_, entries) = read_directory(source)?;
    let (gone, kept): (Vec<&DirectoryEntry>, Vec<&DirectoryEntry>) =
        entries.iter().partition(|entry| return entry.name.eq_ignore_ascii_case(name));
    match gone.len()
    {
        0 => return Err(AppError::Usage(format!("IMG archive holds no entry `{name}`"))),
        1 =>
        {}
        _ =>
        {
            return Err(AppError::Usage(format!(
                "IMG directory contains more than one entry named `{name}`; refusing an ambiguous transform"
            )));
        }
    }
    let mut layout = ArchiveLayout::for_entries(kept.len())?;
    for entry in kept
    {
        layout.keep(entry)?;
    }
    return layout.finish(Vec::new());
}

fn validate_new_name(name: &str) -> Result<(), AppError>
{
    if name.trim().is_empty()
    {
        return Err(AppError::Usage("IMG entry name cannot be empty".to_string()));
    }
    if name.len() > NAME_BYTES - 1
    {
        return Err(AppError::Usage(format!(
            "IMG entry name is {} bytes; the directory field holds at most {}",
            name.len(),
            NAME_BYTES - 1
        )));
    }
    if !name.is_ascii()
        || name
            .chars()
            .any(|character| character.is_control() || matches!(character, '/' | '\\' | ':'))
    {
        return Err(AppError::Usage(format!(
            "IMG entry name {name:?} is not a plain ASCII file name"
        )));
    }
    return Ok(());
}
