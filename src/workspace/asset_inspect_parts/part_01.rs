use crate::prelude::*;
use super::content_identity::sha256_bytes;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};

const SECTOR_BYTES: u64 = 2048;
/// A `u16` or `u32` directory field is two or four little-endian bytes.
const U16_BYTES: usize = 2;
const U32_BYTES: usize = 4;
/// The header is the magic and the entry count.
const HEADER_BYTES: usize = 2 * U32_BYTES;
/// Field offsets inside one 32-byte directory entry.
const ENTRY_STREAMING_AT: usize = U32_BYTES;
const ENTRY_ARCHIVE_AT: usize = U32_BYTES + U16_BYTES;
const ENTRY_NAME_AT: usize = 2 * U32_BYTES;
const VER2_MAGIC: &[u8; 4] = b"VER2";
const ENTRY_BYTES: usize = 32;
const NAME_BYTES: usize = 24;
/// Bound the directory read so a corrupt count cannot allocate unbounded memory.
const MAX_ENTRIES: u32 = 1_000_000;
const COPY_BUFFER_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImgEntry
{
    pub(crate) name: String,
    pub(crate) offset_sectors: u32,
    pub(crate) streaming_sectors: u16,
    pub(crate) archive_sectors: u16,
    pub(crate) bytes: u64,
    /// The entry's data lies outside the archive file (corrupt directory).
    pub(crate) out_of_bounds: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImgInfo
{
    pub(crate) file: String,
    pub(crate) file_bytes: u64,
    pub(crate) entries: u32,
    pub(crate) total_entry_bytes: u64,
    pub(crate) out_of_bounds: u32,
    /// Entries matching the filter (all entries when no filter is set).
    pub(crate) matched: usize,
    /// The entries returned by the limit/filter, not necessarily all of them.
    pub(crate) listed: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) filter: Option<String>,
    pub(crate) sample: Vec<ImgEntry>,
}

/// Inspect a `VER2` IMG. `limit` bounds the returned sample; `filter` matches
/// names case-insensitively.
pub(crate) fn inspect_img_archive(
    path: &Path,
    limit: usize,
    filter: Option<&str>,
) -> Result<ImgInfo, AppError>
{
    let mut file = fs::File::open(path)
        .with_context(|| format!("open IMG {}", path.display()))?;
    let file_bytes = file
        .metadata()
        .with_context(|| format!("metadata {}", path.display()))?
        .len();
    let mut header = [0u8; HEADER_BYTES];
    file.read_exact(&mut header)
        .with_context(|| format!("read IMG header {}", path.display()))?;
    if &header[..U32_BYTES] != VER2_MAGIC
    {
        return Err(AppError::Usage(format!(
            "{} is not a VER2 IMG archive (found {:?}); RPF/other archive formats are not inspected here",
            path.display(),
            String::from_utf8_lossy(&header[..U32_BYTES])
        )));
    }
    let entries = u32_le(&header, U32_BYTES);
    if entries > MAX_ENTRIES
    {
        return Err(AppError::Usage(format!(
            "IMG {} declares {entries} entries, above the safety cap",
            path.display()
        )));
    }
    let directory_bytes = u64::from(entries)
        .checked_mul(ENTRY_BYTES as u64)
        .ok_or_else(|| AppError::Usage("IMG directory size overflow".to_string()))?;
    let available = file_bytes.saturating_sub(HEADER_BYTES as u64);
    if directory_bytes > available
    {
        return Err(AppError::Usage(format!(
            "IMG {} declares {entries} entries but the file is too small for its directory",
            path.display()
        )));
    }
    file.seek(SeekFrom::Start(HEADER_BYTES as u64))
        .with_context(|| format!("seek IMG directory {}", path.display()))?;
    let mut directory = vec![0u8; directory_bytes as usize];
    file.read_exact(&mut directory)
        .with_context(|| format!("read IMG directory {}", path.display()))?;

    let filter = filter
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty());
    let mut sample = Vec::new();
    let mut matched = 0usize;
    let mut total_entry_bytes = 0u64;
    let mut out_of_bounds = 0u32;
    for index in 0..entries as usize
    {
        let start = index * ENTRY_BYTES;
        let entry = &directory[start..start + ENTRY_BYTES];
        let offset_sectors = u32_le(entry, 0);
        let streaming_sectors = u16_le(entry, ENTRY_STREAMING_AT);
        let archive_sectors = u16_le(entry, ENTRY_ARCHIVE_AT);
        let name = padded_name(&entry[ENTRY_NAME_AT..ENTRY_NAME_AT + NAME_BYTES]);
        let sectors = if archive_sectors == 0
        {
            u64::from(streaming_sectors)
        }
        else
        {
            u64::from(archive_sectors)
        };
        let bytes = sectors.saturating_mul(SECTOR_BYTES);
        total_entry_bytes = total_entry_bytes.saturating_add(bytes);
        let data_end = u64::from(offset_sectors)
            .saturating_mul(SECTOR_BYTES)
            .saturating_add(bytes);
        let entry_out_of_bounds = data_end > file_bytes;
        if entry_out_of_bounds
        {
            out_of_bounds += 1;
        }
        if let Some(filter) = &filter
            && !name.to_ascii_lowercase().contains(filter)
        {
            continue;
        }
        matched += 1;
        if sample.len() >= limit
        {
            continue;
        }
        sample.push(ImgEntry {
            name,
            offset_sectors,
            streaming_sectors,
            archive_sectors,
            bytes,
            out_of_bounds: entry_out_of_bounds,
        });
    }
    let listed = sample.len();
    return Ok(ImgInfo {
        file: path.display().to_string(),
        file_bytes,
        entries,
        total_entry_bytes,
        out_of_bounds,
        matched,
        listed,
        filter,
        sample,
    });
}

fn read_directory(path: &Path) -> Result<(u64, Vec<DirectoryEntry>), AppError>
{
    return read_directory_inner(path, BoundsCheck::Enforced);
}

/// Read the directory without refusing an out-of-bounds entry, so `asset
/// verify` can report every structural problem instead of stopping at the first.
fn read_directory_lenient(path: &Path) -> Result<(u64, Vec<DirectoryEntry>), AppError>
{
    return read_directory_inner(path, BoundsCheck::Lenient);
}

fn validate_new_name(name: &str) -> Result<(), AppError>
{
    if name.trim().is_empty()
    {
        return Err(AppError::Usage(
            "IMG entry name cannot be empty".to_string(),
        ));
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
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || name.chars().any(|character| {
            character.is_control() || matches!(character, '/' | '\\' | ':')
        })
    {
        return Err(AppError::Usage(format!(
            "IMG entry name {name:?} is not a plain ASCII file name"
        )));
    }
    return Ok(());
}

#[derive(Clone, Debug)]
struct DirectoryEntry
{
    raw: [u8; ENTRY_BYTES],
    name: String,
    offset_sectors: u32,
    streaming_sectors: u16,
    archive_sectors: u16,
}

impl DirectoryEntry
{
    fn bytes(&self) -> u64
    {
        return self.sectors().saturating_mul(SECTOR_BYTES);
    }

    fn sectors(&self) -> u64
    {
        return if self.archive_sectors == 0
        {
            u64::from(self.streaming_sectors)
        }
        else
        {
            u64::from(self.archive_sectors)
        };
    }

    fn data_offset(&self) -> u64
    {
        return u64::from(self.offset_sectors).saturating_mul(SECTOR_BYTES);
    }
}

/// Whether an out-of-bounds directory entry is an error or is reported as-is.
#[derive(Clone, Copy)]
enum BoundsCheck
{
    Enforced,
    Lenient,
}

impl BoundsCheck
{
    fn is_enforced(self) -> bool
    {
        return matches!(self, BoundsCheck::Enforced);
    }
}

fn find_entry<'a>(
    entries: &'a [DirectoryEntry],
    name: &str,
) -> Result<Option<&'a DirectoryEntry>, AppError>
{
    let wanted = name.to_ascii_lowercase();
    let matches = entries
        .iter()
        .filter(|entry| entry.name.to_ascii_lowercase() == wanted)
        .collect::<Vec<_>>();
    return match matches.as_slice()
    {
        [] => Ok(None),
        [entry] => Ok(Some(*entry)),
        _ =>
        {
            Err(AppError::Usage(format!(
                "IMG directory contains more than one entry named `{name}`; refusing an ambiguous transform"
            )))
        }
    };
}

fn copy_range(
    source: &mut fs::File,
    output: &mut impl Write,
    offset: u64,
    bytes: u64,
) -> Result<(), AppError>
{
    source.seek(SeekFrom::Start(offset))?;
    let mut remaining = bytes;
    let mut buffer = vec![0u8; COPY_BUFFER_BYTES.min(bytes.max(1) as usize)];
    while remaining > 0
    {
        let take = remaining.min(buffer.len() as u64) as usize;
        source.read_exact(&mut buffer[..take])?;
        output.write_all(&buffer[..take])?;
        remaining -= take as u64;
    }
    return Ok(());
}

fn new_output_path(source: &Path, output: &Path) -> Result<PathBuf, AppError>
{
    // A bare file name (`out.img`) names the working folder; its own parent is
    // the empty path, which is no directory.
    let output = &crate::reporting::absolute_path(output.to_path_buf());
    if output.exists()
    {
        return Err(AppError::Usage(format!(
            "derived IMG output already exists: {}; refusing to overwrite it",
            output.display()
        )));
    }
    let parent = output.parent().ok_or_else(|| {
        AppError::Usage(format!(
            "derived IMG output has no parent directory: {}",
            output.display()
        ))
    })?;
    if !parent.is_dir()
    {
        return Err(AppError::Usage(format!(
            "derived IMG output directory does not exist: {}",
            parent.display()
        )));
    }
    let source_canonical = fs::canonicalize(source).unwrap_or_else(|_| source.to_path_buf());
    let name = output.file_name().ok_or_else(|| {
        AppError::Usage(format!(
            "derived IMG output has no file name: {}",
            output.display()
        ))
    })?;
    let absolute = fs::canonicalize(parent)
        .map(|parent| parent.join(name))
        .map_err(|err| {
            AppError::Usage(format!(
                "resolve derived IMG directory {}: {err}",
                parent.display()
            ))
        })?;
    if absolute == source_canonical
    {
        return Err(AppError::Usage(format!(
            "refusing to write a derived IMG over its source {}",
            source.display()
        )));
    }
    return Ok(absolute);
}

fn temporary_sibling(output: &Path) -> PathBuf
{
    let name = output
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("image");
    return output.with_file_name(format!(
        ".{name}.tmp-{}-{}",
        std::process::id(),
        unix_now()
    ));
}

fn u16_le(bytes: &[u8], offset: usize) -> u16
{
    let mut array = [0u8; U16_BYTES];
    array.copy_from_slice(&bytes[offset..offset + U16_BYTES]);
    return u16::from_le_bytes(array);
}

fn u32_le(bytes: &[u8], offset: usize) -> u32
{
    let mut array = [0u8; U32_BYTES];
    array.copy_from_slice(&bytes[offset..offset + U32_BYTES]);
    return u32::from_le_bytes(array);
}

fn padded_name(raw: &[u8]) -> String
{
    let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
    return String::from_utf8_lossy(&raw[..end]).trim().to_string();
}

fn read_directory_inner(
    path: &Path,
    bounds: BoundsCheck,
) -> Result<(u64, Vec<DirectoryEntry>), AppError>
{
    let mut file = fs::File::open(path)
        .with_context(|| format!("open IMG {}", path.display()))?;
    let file_bytes = file
        .metadata()
        .with_context(|| format!("metadata {}", path.display()))?
        .len();
    let mut header = [0u8; HEADER_BYTES];
    file.read_exact(&mut header)
        .with_context(|| format!("read IMG header {}", path.display()))?;
    if &header[..U32_BYTES] != VER2_MAGIC
    {
        return Err(AppError::Usage(format!(
            "{} is not a VER2 IMG archive; only VER2 directories can be transformed here",
            path.display()
        )));
    }
    let entries = u32_le(&header, U32_BYTES);
    if entries > MAX_ENTRIES
    {
        return Err(AppError::Usage(format!(
            "IMG {} declares {entries} entries, above the safety cap",
            path.display()
        )));
    }
    let directory_bytes = u64::from(entries)
        .checked_mul(ENTRY_BYTES as u64)
        .ok_or_else(|| AppError::Usage("IMG directory size overflow".to_string()))?;
    if directory_bytes > file_bytes.saturating_sub(HEADER_BYTES as u64)
    {
        return Err(AppError::Usage(format!(
            "IMG {} declares {entries} entries but the file is too small for its directory",
            path.display()
        )));
    }
    file.seek(SeekFrom::Start(HEADER_BYTES as u64))?;
    let mut directory = vec![0u8; directory_bytes as usize];
    file.read_exact(&mut directory)
        .with_context(|| format!("read IMG directory {}", path.display()))?;
    let mut parsed = Vec::with_capacity(entries as usize);
    for index in 0..entries as usize
    {
        let start = index * ENTRY_BYTES;
        let mut raw = [0u8; ENTRY_BYTES];
        raw.copy_from_slice(&directory[start..start + ENTRY_BYTES]);
        let offset_sectors = u32_le(&raw, 0);
        let streaming_sectors = u16_le(&raw, ENTRY_STREAMING_AT);
        let archive_sectors = u16_le(&raw, ENTRY_ARCHIVE_AT);
        let entry = DirectoryEntry {
            name: padded_name(&raw[ENTRY_NAME_AT..ENTRY_NAME_AT + NAME_BYTES]),
            offset_sectors,
            streaming_sectors,
            archive_sectors,
            raw,
        };
        let end = entry
            .data_offset()
            .saturating_add(entry.bytes());
        if bounds.is_enforced() && end > file_bytes
        {
            return Err(AppError::Usage(format!(
                "IMG {} entry `{}` points outside the archive ({} > {file_bytes}); refusing to transform a corrupt directory",
                path.display(),
                entry.name,
                end
            )));
        }
        parsed.push(entry);
    }
    return Ok((file_bytes, parsed));
}
