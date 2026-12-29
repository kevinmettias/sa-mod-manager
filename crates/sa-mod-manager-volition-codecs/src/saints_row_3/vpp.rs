//! Reading the VPP_PC version 6 packfiles of Saints Row: The Third, and picking
//! the layout: the Remastered uses the same version number for a wider one.

use std::io::{Read, Seek, SeekFrom};

use super::{original, remastered};
use crate::prelude::*;
use crate::saints_row_2::vpp::FileSource;


/// Archives inside an archive: the files of one streamed item.
const CONTAINER_EXTENSION: &str = "str2_pc";

/// Where an archive keeps one entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Entry
{
    pub(super) offset: u64,
    /// Bytes the entry takes in the archive.
    pub(super) stored_length: u64,
    pub(super) packing: Packing,
}

/// How the bytes of an entry are packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Packing
{
    None,
    /// LZ4 blocks, each behind a header, which make a file of this length.
    Blocks(u64),
    /// A zlib stream with `before` bytes ahead of the file.
    Stream { before: u64, length: u64 },
}

impl Entry
{
    /// The bytes of the file, from those that the archive has for it.
    fn unpack(self, stored: Vec<u8>) -> Result<Vec<u8>, String>
    {
        return match self.packing
        {
            Packing::None => Ok(stored),
            Packing::Blocks(length) => remastered::unpack(&stored, length),
            Packing::Stream { before, length } => original::unpack(&stored, before, length),
        };
    }
}

/// The entries of an archive of the original game that packs nothing, by their names in
/// lower case: the absolute place of each and its length.
pub fn parse_vpp6_index<R>(
    file_len: u64,
    mut read: R,
) -> Result<BTreeMap<String, (u64, u64)>, String>
where
    R: FnMut(u64, u64) -> Result<Vec<u8>, String>,
{
    let plain = |(name, entry): (String, Entry)| {
        return match entry.packing
        {
            Packing::None => Ok((name, (entry.offset, entry.stored_length))),
            Packing::Blocks(_) | Packing::Stream { .. } => Err(format!("compressed entry `{name}` is not supported")),
        };
    };
    return original::read_index(file_len, &mut read)?.into_iter().map(plain).collect();
}

/// Read one entry of an archive in either layout.
fn read_entry<R>(file_len: u64, name: &str, read: &mut R) -> Result<Option<Vec<u8>>, String>
where
    R: FnMut(u64, u64) -> Result<Vec<u8>, String>,
{
    let Some(entry) = read_index(file_len, read)?.remove(&name.to_ascii_lowercase()) else
    {
        return Ok(None);
    };
    return read_stored(entry, name, read).map(Some);
}

/// The entries of an archive in either layout, by their names in lower case.
fn read_index<R>(file_len: u64, read: &mut R) -> Result<BTreeMap<String, Entry>, String>
where
    R: FnMut(u64, u64) -> Result<Vec<u8>, String>,
{
    if let Some(entries) = remastered::read_index(file_len, read)?
    {
        return Ok(entries);
    }
    return original::read_index(file_len, read);
}

fn read_stored<R>(entry: Entry, name: &str, read: &mut R) -> Result<Vec<u8>, String>
where
    R: FnMut(u64, u64) -> Result<Vec<u8>, String>,
{
    let stored = read(entry.offset, entry.stored_length)?;
    return entry.unpack(stored).map_err(|reason| return format!("entry `{name}`: {reason}"));
}

/// Hand over every file of a kind that the containers of an archive hold, a
/// container after the other. False when there is no such archive.
pub(super) fn each_nested_file<S: FileSource>(
    source: &S,
    archive: &str,
    extension: &str,
    mut take: impl FnMut(&[u8]) -> Result<(), String>,
) -> Result<bool, String>
{
    let Some(file_len) = source.archive_len(archive)? else
    {
        return Ok(false);
    };
    let mut read = |offset, length| source.read_archive_range(archive, offset, length);
    let is_kind = |name: &str, kind: &str| return name.rsplit_once('.').is_some_and(|(_, extension)| return extension == kind);
    let containers = read_index(file_len, &mut read).map_err(|reason| format!("parse packfile {archive}: {reason}"))?;
    for (container, place) in containers.into_iter().filter(|(name, _)| return is_kind(name, CONTAINER_EXTENSION))
    {
        let context = |reason| format!("parse packfile {archive}, `{container}`: {reason}");
        if place.packing != Packing::None
        {
            return Err(context("a packed container is not supported".to_string()));
        }
        // Only the index and the files that are wanted: the models beside them are large.
        let mut inner = |offset: u64, length: u64| {
            let is_within = offset.checked_add(length).is_some_and(|end| return end <= place.stored_length);
            let start = place.offset.checked_add(offset).filter(|_| return is_within);
            return read(start.ok_or_else(|| "truncated range".to_string())?, length);
        };
        for (name, entry) in read_index(place.stored_length, &mut inner).map_err(context)?
        {
            if is_kind(&name, extension)
            {
                let file = read_stored(entry, &name, &mut inner).map_err(context)?;
                take(&file).map_err(|reason| return context(format!("`{name}`: {reason}")))?;
            }
        }
    }
    return Ok(true);
}

/// Hand over the name and the place of every file in the containers of an archive that
/// `is_wanted` lets through, a container after the other. False when there is no such archive.
pub(super) fn each_nested_place<S: FileSource>(source: &S, archive: &str, is_wanted: impl Fn(&str) -> bool, mut take: impl FnMut(&str, String, Entry)) -> Result<bool, String>
{
    let Some(file_len) = source.archive_len(archive)? else
    {
        return Ok(false);
    };
    let mut read = |offset, length| return source.read_archive_range(archive, offset, length);
    let containers = read_index(file_len, &mut read).map_err(|reason| return format!("parse packfile {archive}: {reason}"))?;
    let end = format!(".{CONTAINER_EXTENSION}");
    let containers = containers.into_iter().filter_map(|(name, place)| return Some((name.strip_suffix(&end)?.to_string(), place)));
    for (container, place) in containers.filter(|(name, place)| return place.packing == Packing::None && is_wanted(name))
    {
        let mut inner = |offset: u64, length: u64| {
            let is_within = offset.checked_add(length).is_some_and(|end| return end <= place.stored_length);
            let start = place.offset.checked_add(offset).filter(|_| return is_within);
            return read(start.ok_or_else(|| return "truncated range".to_string())?, length);
        };
        for (name, entry) in read_index(place.stored_length, &mut inner).map_err(|reason| return format!("parse packfile {archive}, `{container}`: {reason}"))?
        {
            take(&container, name, Entry { offset: entry.offset.saturating_add(place.offset), ..entry });
        }
    }
    return Ok(true);
}

/// Read a file that [`each_nested_place`] gave the place of.
pub(super) fn read_place<S: FileSource>(source: &S, archive: &str, place: Entry) -> Result<Vec<u8>, String>
{
    return place.unpack(source.read_archive_range(archive, place.offset, place.stored_length)?);
}

/// Read one entry of an archive that is an entry itself.
pub(super) fn read_nested_entry(archive: &[u8], name: &str) -> Result<Option<Vec<u8>>, String>
{
    let file_len = u64::try_from(archive.len()).unwrap_or(u64::MAX);
    return read_entry(file_len, name, &mut |offset, length| {
        let range = usize::try_from(offset)
            .ok()
            .zip(usize::try_from(length).ok())
            .and_then(|(start, length)| Some(start..start.checked_add(length)?));
        return range
            .and_then(|range| archive.get(range))
            .map(<[u8]>::to_vec)
            .ok_or_else(|| "truncated range".to_string());
    });
}

/// Read one named entry from a VPP_PC v6 archive through a file source. The
/// Remastered keeps `<name>.cvbm_pc` inside the entry `<name>.str2_pc`, which is
/// an archive too, so that one is looked in next.
pub fn read_vpp6_entry_from<S: FileSource>(
    source: &S,
    archive: &str,
    name: &str,
) -> Result<Option<Vec<u8>>, String>
{
    let Some(file_len) = source.archive_len(archive)? else
    {
        return Ok(None);
    };
    let mut read = |offset, length| source.read_archive_range(archive, offset, length);
    let context = |reason| format!("parse packfile {archive}: {reason}");
    if let Some(bytes) = read_entry(file_len, name, &mut read).map_err(context)?
    {
        return Ok(Some(bytes));
    }
    let Some((stem, _)) = name.rsplit_once('.') else
    {
        return Ok(None);
    };
    let container = format!("{stem}.{CONTAINER_EXTENSION}");
    let Some(nested) = read_entry(file_len, &container, &mut read).map_err(context)? else
    {
        return Ok(None);
    };
    return read_nested_entry(&nested, name)
        .map_err(|reason| format!("parse packfile {archive}, `{container}`: {reason}"));
}

pub(super) struct Archive
{
    path: PathBuf,
    entries: BTreeMap<String, (u64, u64)>,
}

pub(super) fn open_archive(path: &Path) -> Result<Archive, AppError>
{
    let context = || format!("parse packfile {}", path.display());
    let mut file = fs::File::open(path).with_context(context)?;
    let file_len = file.metadata().with_context(context)?.len();
    let entries = parse_vpp6_index(file_len, |offset, length| {
        read_range_from(&mut file, offset, length)
    })
    .map_err(|reason| AppError::Usage(format!("parse packfile {}: {reason}", path.display())))?;
    return Ok(Archive {
        path: path.to_path_buf(),
        entries,
    });
}

impl Archive
{
    pub(super) fn read_entry(&self, name: &str) -> Result<Option<Vec<u8>>, AppError>
    {
        let key = name.to_ascii_lowercase();
        let Some(&(offset, length)) = self.entries.get(&key) else
        {
            return Ok(None);
        };
        let mut file = fs::File::open(&self.path)
            .with_context(|| format!("open packfile {}", self.path.display()))?;
        let bytes = read_range_from(&mut file, offset, length).map_err(|reason| {
            AppError::Usage(format!("read packfile {}: {reason}", self.path.display()))
        })?;
        return Ok(Some(bytes));
    }
}

fn read_range_from(file: &mut fs::File, offset: u64, length: u64) -> Result<Vec<u8>, String>
{
    let length = usize::try_from(length).map_err(|_| "range length too large".to_string())?;
    let mut out = vec![0u8; length];
    file.seek(SeekFrom::Start(offset))
        .map_err(|err| format!("seek failed: {err}"))?;
    file.read_exact(&mut out)
        .map_err(|err| format!("truncated range: {err}"))?;
    return Ok(out);
}

pub(super) fn c_string(bytes: &[u8], offset: usize) -> Result<String, String>
{
    let Some(rest) = bytes.get(offset..) else
    {
        return Err("packfile name offset lies past the names table".to_string());
    };
    let end = rest.iter().position(|byte| *byte == 0).unwrap_or(rest.len());
    let value = rest
        .get(..end)
        .ok_or_else(|| "packfile name range invalid".to_string())?;
    return Ok(String::from_utf8_lossy(value).into_owned());
}

pub(super) fn read_u32(bytes: &[u8], offset: usize) -> Option<u32>
{
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    let array: [u8; 4] = slice.try_into().ok()?;
    return Some(u32::from_le_bytes(array));
}
