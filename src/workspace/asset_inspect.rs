//! Inspection and derived transformations of GTA SA IMG archives (`VER2`).
//!
//! The archive begins with the ASCII magic `VER2`, an entry count, then one
//! 32-byte directory entry per file: sector offset, streaming sectors, archive
//! sectors and a 24-byte name. Data is addressed in 2048-byte sectors.
//!
//! Transformations write a *derived* archive and never the source: entries are
//! re-addressed into a freshly laid-out data area, untouched data is copied
//! verbatim, the replacement payload is padded to whole sectors, and the result
//! is reopened and checked (directory, bounds, target bytes) before it is
//! reported.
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

/// What an IMG transformation changed, with identities for both sides.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImgTransformReport
{
    pub(crate) source: String,
    pub(crate) output: String,
    pub(crate) source_sha256: String,
    pub(crate) output_sha256: String,
    pub(crate) entry: String,
    pub(crate) replaced: bool,
    pub(crate) entries: u32,
    pub(crate) payload_bytes: u64,
    pub(crate) payload_sha256: String,
    pub(crate) sectors: u16,
}

/// Add or replace one entry in a derived `VER2` archive. `payload` is copied
/// from the caller's file and padded to whole sectors. The source archive is
/// never written, and every untouched entry is hashed before and after the
/// transform to prove it was preserved.
pub(crate) fn replace_img_entry(
    source: &Path,
    entry_name: &str,
    payload: &Path,
    output: &Path,
) -> Result<ImgTransformReport, AppError>
{
    let (_, entries) = read_directory(source)?;
    let existing = find_entry(&entries, entry_name)?;
    let replaced = existing.is_some();
    let name = existing
        .map(|entry| entry.name.clone())
        .unwrap_or_else(|| entry_name.to_string());
    if !replaced
    {
        validate_new_name(&name)?;
    }
    let payload_bytes = fs::read(payload)
        .with_context(|| format!("read IMG replacement payload {}", payload.display()))?;
    if payload_bytes.is_empty()
    {
        return Err(AppError::Usage(format!(
            "IMG replacement payload {} is empty",
            payload.display()
        )));
    }
    let sectors = payload_bytes
        .len()
        .div_ceil(SECTOR_BYTES as usize);
    let sectors = u16::try_from(sectors).map_err(|err| {
        AppError::Usage(format!(
            "IMG replacement payload is {sectors} sectors, above the 65535-sector entry limit: {err}"
        ))
    })?;
    let payload_sha256 = sha256_bytes(&payload_bytes);
    let output = new_output_path(source, output)?;
    let source_sha256 = sha256_file(source)?;
    let temporary = temporary_sibling(&output);
    let result = (|| -> Result<(), AppError> {
        let mut source_file = fs::File::open(source)?;
        let output_file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .with_context(|| format!("create derived IMG {}", temporary.display()))?;
        let mut writer = BufWriter::new(output_file);
        let count = entries.len() + usize::from(!replaced);
        let directory_bytes = HEADER_BYTES
            .checked_add(count * ENTRY_BYTES)
            .ok_or_else(|| AppError::Usage("IMG directory size overflow".to_string()))?;
        let data_start_sectors = (directory_bytes as u64).div_ceil(SECTOR_BYTES);
        let mut directory = Vec::with_capacity(count * ENTRY_BYTES);
        let mut cursor = data_start_sectors;
        let mut replacement_written = false;
        for entry in &entries
        {
            let is_target = entry.name.eq_ignore_ascii_case(&name);
            if is_target && replaced
            {
                replacement_written = true;
            }
            let entry_sectors = if is_target && replaced
            {
                u64::from(sectors)
            }
            else
            {
                entry.sectors()
            };
            let offset = u32::try_from(cursor).map_err(|err| {
                AppError::Usage(
                    format!("derived IMG would exceed the 32-bit sector address space: {err}"),
                )
            })?;
            cursor = cursor.checked_add(entry_sectors).ok_or_else(|| {
                AppError::Usage("derived IMG size overflow".to_string())
            })?;
            let mut raw = entry.raw;
            raw[..U32_BYTES].copy_from_slice(&offset.to_le_bytes());
            if is_target && replaced
            {
                if entry.archive_sectors == 0
                {
                    raw[ENTRY_STREAMING_AT..ENTRY_ARCHIVE_AT].copy_from_slice(&sectors.to_le_bytes());
                    raw[ENTRY_ARCHIVE_AT..ENTRY_NAME_AT].copy_from_slice(&0u16.to_le_bytes());
                }
                else
                {
                    raw[ENTRY_STREAMING_AT..ENTRY_ARCHIVE_AT].copy_from_slice(&0u16.to_le_bytes());
                    raw[ENTRY_ARCHIVE_AT..ENTRY_NAME_AT].copy_from_slice(&sectors.to_le_bytes());
                }
            }
            directory.extend_from_slice(&raw);
        }
        if !replaced
        {
            let offset = u32::try_from(cursor).map_err(|err| {
                AppError::Usage(
                    format!("derived IMG would exceed the 32-bit sector address space: {err}"),
                )
            })?;
            cursor
                .checked_add(u64::from(sectors))
                .ok_or_else(|| AppError::Usage("derived IMG size overflow".to_string()))?;
            let mut raw = [0u8; ENTRY_BYTES];
            raw[..U32_BYTES].copy_from_slice(&offset.to_le_bytes());
            raw[ENTRY_STREAMING_AT..ENTRY_ARCHIVE_AT].copy_from_slice(&0u16.to_le_bytes());
            raw[ENTRY_ARCHIVE_AT..ENTRY_NAME_AT].copy_from_slice(&sectors.to_le_bytes());
            raw[ENTRY_NAME_AT..ENTRY_NAME_AT + name.len()].copy_from_slice(name.as_bytes());
            directory.extend_from_slice(&raw);
        }
        if replaced && !replacement_written
        {
            return Err(AppError::Tool(
                "IMG target entry disappeared while laying out the derived directory"
                    .to_string(),
            ));
        }
        let count_u32 = u32::try_from(count).map_err(|err| {
            AppError::Usage(format!("derived IMG entry count exceeds 32 bits: {err}"))
        })?;
        writer.write_all(VER2_MAGIC)?;
        writer.write_all(&count_u32.to_le_bytes())?;
        writer.write_all(&directory)?;
        let data_start = data_start_sectors * SECTOR_BYTES;
        let header_written = HEADER_BYTES as u64 + directory.len() as u64;
        let mut padding = vec![0u8; (data_start - header_written) as usize];
        writer.write_all(&padding)?;
        padding.clear();
        for entry in &entries
        {
            let is_target = entry.name.eq_ignore_ascii_case(&name);
            if is_target && replaced
            {
                writer.write_all(&payload_bytes)?;
                let pad = u64::from(sectors) * SECTOR_BYTES - payload_bytes.len() as u64;
                let mut zeros = vec![0u8; pad as usize];
                writer.write_all(&zeros)?;
                zeros.clear();
            }
            else
            {
                copy_range(
                    &mut source_file,
                    &mut writer,
                    entry.data_offset(),
                    entry.bytes(),
                )?;
            }
        }
        if !replaced
        {
            writer.write_all(&payload_bytes)?;
            let pad = u64::from(sectors) * SECTOR_BYTES - payload_bytes.len() as u64;
            writer.write_all(&vec![0u8; pad as usize])?;
        }
        writer.flush()?;
        writer.get_ref().sync_all()?;
        return Ok(());
    })();
    if let Err(err) = result
    {
        let _ = fs::remove_file(&temporary);
        return Err(err);
    }
    fs::rename(&temporary, &output).with_context(|| {
        format!(
            "publish derived IMG {} to {}",
            temporary.display(),
            output.display()
        )
    })?;
    if sha256_file(source)? != source_sha256
    {
        return Err(AppError::Tool(format!(
            "source IMG {} changed during the transform; the source was not written by this operation",
            source.display()
        )));
    }

    // Independent verification: reopen the derived directory, check bounds and
    // names, compare the target's bytes, and hash every untouched entry against
    // the corresponding range in the source.
    let (_, derived_entries) = read_directory(&output)?;
    if derived_entries.len() != entries.len() + usize::from(!replaced)
    {
        return Err(AppError::Tool(
            "derived IMG directory count does not match the expected layout".to_string(),
        ));
    }
    let Some(target) = find_entry(&derived_entries, &name)? else
    {
        return Err(AppError::Tool(
            "derived IMG is missing the transformed entry".to_string(),
        ));
    };
    let target_bytes = read_entry_bytes(&output, target)?;
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if target_bytes.len() != usize::from(sectors) * SECTOR_BYTES as usize
        || &target_bytes[..payload_bytes.len()] != payload_bytes.as_slice()
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || target_bytes[payload_bytes.len()..].iter().any(|byte| *byte != 0)
    {
        return Err(AppError::Tool(
            "derived IMG target entry does not contain the replacement payload".to_string(),
        ));
    }
    for (before, after) in entries.iter().zip(derived_entries.iter())
    {
        if after.name.eq_ignore_ascii_case(&name)
        {
            continue;
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if before.name != after.name
            || before.sectors() != after.sectors()
            || entry_range_sha256(source, before)? != entry_range_sha256(&output, after)?
        {
            return Err(AppError::Tool(format!(
                "derived IMG did not preserve entry `{}`",
                before.name
            )));
        }
    }
    return Ok(ImgTransformReport {
        source: source.display().to_string(),
        output: output.display().to_string(),
        source_sha256,
        output_sha256: sha256_file(&output)?,
        entry: name,
        replaced,
        entries: derived_entries.len() as u32,
        payload_bytes: payload_bytes.len() as u64,
        payload_sha256,
        sectors,
    });
}

/// What an IMG removal changed, with identities for both sides.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImgRemoveReport
{
    pub(crate) source: String,
    pub(crate) output: String,
    pub(crate) source_sha256: String,
    pub(crate) output_sha256: String,
    pub(crate) entry: String,
    pub(crate) entries: u32,
}

fn read_entry_bytes(path: &Path, entry: &DirectoryEntry) -> Result<Vec<u8>, AppError>
{
    let mut file = fs::File::open(path)?;
    file.seek(SeekFrom::Start(entry.data_offset()))?;
    let mut bytes = vec![0u8; entry.bytes() as usize];
    file.read_exact(&mut bytes)?;
    return Ok(bytes);
}

/// Remove one entry into a derived archive. Every remaining entry is copied and
/// independently compared with its source range; the source is never written.
pub(crate) fn remove_img_entry(
    source: &Path,
    entry_name: &str,
    output: &Path,
) -> Result<ImgRemoveReport, AppError>
{
    let (_, entries) = read_directory(source)?;
    let target = find_entry(&entries, entry_name)?.ok_or_else(|| {
        AppError::Usage(format!(
            "IMG {} has no entry named `{entry_name}`",
            source.display()
        ))
    })?;
    let target_name = target.name.clone();
    let output = new_output_path(source, output)?;
    let source_sha256 = sha256_file(source)?;
    let remaining = entries
        .iter()
        .filter(|entry| !entry.name.eq_ignore_ascii_case(&target_name))
        .collect::<Vec<_>>();
    let temporary = temporary_sibling(&output);
    let result = (|| -> Result<(), AppError> {
        let mut source_file = fs::File::open(source)?;
        let output_file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let mut writer = BufWriter::new(output_file);
        let count = remaining.len();
        let directory_bytes = HEADER_BYTES + count * ENTRY_BYTES;
        let data_start_sectors = (directory_bytes as u64).div_ceil(SECTOR_BYTES);
        let mut directory = Vec::with_capacity(count * ENTRY_BYTES);
        let mut cursor = data_start_sectors;
        for entry in &remaining
        {
            let offset = u32::try_from(cursor).map_err(|err| {
                AppError::Usage(
                    format!("derived IMG would exceed the 32-bit sector address space: {err}"),
                )
            })?;
            cursor = cursor
                .checked_add(entry.sectors())
                .ok_or_else(|| AppError::Usage("derived IMG size overflow".to_string()))?;
            let mut raw = entry.raw;
            raw[..U32_BYTES].copy_from_slice(&offset.to_le_bytes());
            directory.extend_from_slice(&raw);
        }
        writer.write_all(VER2_MAGIC)?;
        let count = u32::try_from(count)
            .map_err(|err| AppError::Usage(format!("derived IMG entry count exceeds 32 bits: {err}")))?;
        writer.write_all(&count.to_le_bytes())?;
        writer.write_all(&directory)?;
        let data_start = data_start_sectors * SECTOR_BYTES;
        let header_written = HEADER_BYTES as u64 + directory.len() as u64;
        writer.write_all(&vec![0u8; (data_start - header_written) as usize])?;
        for entry in &remaining
        {
            copy_range(
                &mut source_file,
                &mut writer,
                entry.data_offset(),
                entry.bytes(),
            )?;
        }
        writer.flush()?;
        writer.get_ref().sync_all()?;
        return Ok(());
    })();
    if let Err(err) = result
    {
        let _ = fs::remove_file(&temporary);
        return Err(err);
    }
    fs::rename(&temporary, &output)?;
    if sha256_file(source)? != source_sha256
    {
        return Err(AppError::Tool(format!(
            "source IMG {} changed during the transform; the source was not written by this operation",
            source.display()
        )));
    }
    let (_, derived) = read_directory(&output)?;
    if derived.len() != remaining.len()
        || find_entry(&derived, &target_name)?.is_some()
    {
        let _ = fs::remove_file(&output);
        return Err(AppError::Tool(
            "derived IMG did not remove exactly the requested entry".to_string(),
        ));
    }
    for (before, after) in remaining.iter().zip(derived.iter())
    {
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if before.name != after.name
            || before.sectors() != after.sectors()
            || entry_range_sha256(source, before)? != entry_range_sha256(&output, after)?
        {
            let _ = fs::remove_file(&output);
            return Err(AppError::Tool(format!(
                "derived IMG did not preserve entry `{}`",
                before.name
            )));
        }
    }
    return Ok(ImgRemoveReport {
        source: source.display().to_string(),
        output: output.display().to_string(),
        source_sha256,
        output_sha256: sha256_file(&output)?,
        entry: target_name,
        entries: derived.len() as u32,
    });
}

fn hex_lower(bytes: &[u8]) -> String
{
    return bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
}

fn entry_range_sha256(path: &Path, entry: &DirectoryEntry) -> Result<String, AppError>
{
    let mut file = fs::File::open(path)?;
    file.seek(SeekFrom::Start(entry.data_offset()))?;
    let mut hasher = sha2::Sha256::new();
    use sha2::Digest;
    let mut remaining = entry.bytes();
    let mut buffer = vec![0u8; COPY_BUFFER_BYTES.min(remaining.max(1) as usize)];
    while remaining > 0
    {
        let take = remaining.min(buffer.len() as u64) as usize;
        file.read_exact(&mut buffer[..take])?;
        hasher.update(&buffer[..take]);
        remaining -= take as u64;
    }
    return Ok(format!("sha256:{}", hex_lower(&hasher.finalize())));
}

/// Extracted entry identity and bytes.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImgEntryReport
{
    pub(crate) source: String,
    pub(crate) output: String,
    pub(crate) entry: String,
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
}

/// Extract one entry to a derived file. The archive's sector padding is
/// preserved because `VER2` does not record an unpadded length.
pub(crate) fn extract_img_entry(
    source: &Path,
    entry_name: &str,
    output: &Path,
) -> Result<ImgEntryReport, AppError>
{
    let (_, entries) = read_directory(source)?;
    let entry = find_entry(&entries, entry_name)?.ok_or_else(|| {
        AppError::Usage(format!(
            "IMG {} has no entry named `{entry_name}`",
            source.display()
        ))
    })?;
    let output = new_output_path(source, output)?;
    let temporary = temporary_sibling(&output);
    let result = (|| -> Result<(), AppError> {
        let mut source_file = fs::File::open(source)?;
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let mut writer = BufWriter::new(file);
        copy_range(
            &mut source_file,
            &mut writer,
            entry.data_offset(),
            entry.bytes(),
        )?;
        writer.flush()?;
        writer.get_ref().sync_all()?;
        return Ok(());
    })();
    if let Err(err) = result
    {
        let _ = fs::remove_file(&temporary);
        return Err(err);
    }
    fs::rename(&temporary, &output)?;
    let expected = entry_range_sha256(source, entry)?;
    let actual = sha256_file(&output)?;
    if actual != expected
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || fs::metadata(&output).map(|metadata| metadata.len()).unwrap_or(0)
            != entry.bytes()
    {
        let _ = fs::remove_file(&output);
        return Err(AppError::Tool(format!(
            "extracted IMG entry `{}` does not match its source bytes; the derived file was removed",
            entry.name
        )));
    }
    return Ok(ImgEntryReport {
        source: source.display().to_string(),
        output: output.display().to_string(),
        entry: entry.name.clone(),
        bytes: entry.bytes(),
        sha256: actual,
    });
}

/// Structural verification of a VER2 archive: bounds, names, duplicate names
/// and overlapping data ranges.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImgVerification
{
    pub(crate) file: String,
    pub(crate) file_bytes: u64,
    pub(crate) entries: usize,
    pub(crate) valid: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) out_of_bounds: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) empty_names: Vec<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) duplicate_names: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) overlaps: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

/// Verify every structural invariant the manager relies on before it will
/// transform an archive. Unlike a transformation, this reports all problems
/// rather than refusing at the first one.
pub(crate) fn verify_img_archive(path: &Path) -> Result<ImgVerification, AppError>
{
    let (file_bytes, entries) = read_directory_lenient(path)?;
    let mut out_of_bounds = Vec::new();
    let mut empty_names = Vec::new();
    let mut ranges = Vec::new();
    for (index, entry) in entries.iter().enumerate()
    {
        if entry.name.is_empty()
        {
            empty_names.push(index);
        }
        let end = entry.data_offset().saturating_add(entry.bytes());
        if end > file_bytes
        {
            out_of_bounds.push(format!(
                "{}: {}..{} exceeds {file_bytes}",
                entry.name,
                entry.data_offset(),
                end
            ));
        }
        if entry.bytes() > 0
        {
            ranges.push((
                entry.data_offset(),
                end,
                entry.name.clone(),
                index,
            ));
        }
    }
    let mut counted = std::collections::BTreeMap::<String, Vec<String>>::new();
    for entry in &entries
    {
        counted
            .entry(entry.name.to_ascii_lowercase())
            .or_default()
            .push(entry.name.clone());
    }
    let duplicate_names = counted
        .into_iter()
        .filter(|(_, names)| names.len() > 1)
        .map(|(_, names)| names.join(", "))
        .collect::<Vec<_>>();
    ranges.sort_by_key(|(start, end, _, index)| (*start, *end, *index));
    let mut overlaps = Vec::new();
    let mut previous: Option<(u64, String)> = None;
    for (start, end, name, _) in ranges
    {
        if let Some((previous_end, previous_name)) = &previous
            && start < *previous_end
        {
            overlaps.push(format!(
                "`{name}` starts at {start}, inside `{previous_name}` ending at {previous_end}"
            ));
        }
        if previous
            .as_ref()
            .map(|(previous_end, _)| end > *previous_end)
            .unwrap_or(true)
        {
            previous = Some((end, name));
        }
    }
    let valid = out_of_bounds.is_empty()
        && empty_names.is_empty()
        && duplicate_names.is_empty()
        && overlaps.is_empty();
    let mut notes = Vec::new();
    if entries.is_empty()
    {
        notes.push("archive has no entries".to_string());
    }
    notes.push(
        "VER2 does not record an unpadded length; each entry's sector range is its identity"
            .to_string(),
    );
    return Ok(ImgVerification {
        file: path.display().to_string(),
        file_bytes,
        entries: entries.len(),
        valid,
        out_of_bounds,
        empty_names,
        duplicate_names,
        overlaps,
        notes,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the archive under judgment is what these name.
    const SAMPLE_ENTRY_COUNT: u32 = 2;
    const SECOND_SECTOR: u32 = 2;
    const SAMPLE_SECTORS: u16 = 2;
    const SAMPLE_ARCHIVE_SECTORS: usize = 4;
    const SAMPLE_PAYLOAD_BYTES: usize = 10;
    const SAMPLE_LIMIT: usize = 10;
    const SAMPLE_NAME_BYTES: usize = 9;
    const REPLACEMENT_BYTES: usize = 19;
    const ADDED_ENTRY_COUNT: u32 = 3;
    const SAMPLE_ENTRY_BYTES: u64 = 2 * SECTOR_BYTES;
    const SECOND_SECTOR_START: usize = 2 * SECTOR_BYTES as usize;

    #[test]
    fn transforms_a_derived_img_and_preserves_every_other_entry()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-img-transform-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("fixture");
        let source = root.join("gta3.img");
        let original = sample_img();
        fs::write(&source, &original).fixture("write img");

        let extracted = root.join("alpha.bin");
        let report = extract_img_entry(&source, "ALPHA.DFF", &extracted)
            .fixture("extract entry");
        assert_eq!(report.bytes, SECTOR_BYTES);
        let alpha = fs::read(&extracted).fixture("read extracted");
        assert_eq!(&alpha[..SAMPLE_PAYLOAD_BYTES], b"alpha-data");
        assert!(alpha[SAMPLE_PAYLOAD_BYTES..].iter().all(|byte| *byte == 0));

        let payload = root.join("replacement.bin");
        fs::write(&payload, b"replacement-payload").fixture("payload");
        let output = root.join("derived.img");
        let report = replace_img_entry(&source, "alpha.dff", &payload, &output)
            .fixture("replace entry");
        assert!(report.replaced);
        assert_eq!(report.entries, SAMPLE_ENTRY_COUNT);
        assert_eq!(report.sectors, 1);
        assert_eq!(
            fs::read(&source).fixture("source"),
            original,
            "the source archive is never modified"
        );
        let info = inspect_img_archive(&output, SAMPLE_LIMIT, None).fixture("inspect derived");
        assert_eq!(info.entries, SAMPLE_ENTRY_COUNT);
        assert_eq!(info.out_of_bounds, 0);
        let beta = extract_img_entry(&output, "beta.txd", &root.join("beta.bin"))
            .fixture("extract beta");
        assert_eq!(
            fs::read(root.join("beta.bin")).fixture("beta"),
            original[SECOND_SECTOR_START..SECOND_SECTOR_START + SAMPLE_ENTRY_BYTES as usize].to_vec(),
            "the untouched entry's bytes are preserved"
        );
        assert!(beta.bytes > 0);
        let transformed = extract_img_entry(&output, "alpha.dff", &root.join("new-alpha.bin"))
            .fixture("extract new alpha");
        assert!(transformed.bytes > 0);
        let new_alpha = fs::read(root.join("new-alpha.bin")).fixture("new alpha");
        assert_eq!(&new_alpha[..REPLACEMENT_BYTES], b"replacement-payload");

        // Adding a new entry appends it without disturbing the existing two.
        let added = root.join("added.img");
        let report = replace_img_entry(&output, "gamma.txd", &payload, &added)
            .fixture("add entry");
        assert!(!report.replaced);
        assert_eq!(report.entries, ADDED_ENTRY_COUNT);
        let info = inspect_img_archive(&added, SAMPLE_LIMIT, None).fixture("inspect added");
        assert_eq!(info.entries, ADDED_ENTRY_COUNT);
        extract_img_entry(&added, "beta.txd", &root.join("added-beta.bin"))
            .fixture("beta still present");

        // Removing an entry rebuilds the archive and preserves the others.
        let removed = root.join("removed.img");
        let report = remove_img_entry(&added, "beta.txd", &removed)
            .fixture("remove entry");
        assert_eq!(report.entries, SAMPLE_ENTRY_COUNT);
        let info = inspect_img_archive(&removed, SAMPLE_LIMIT, None).fixture("inspect removed");
        assert_eq!(info.entries, SAMPLE_ENTRY_COUNT);
        assert!(
            info.sample
                .iter()
                .all(|entry| !entry.name.eq_ignore_ascii_case("beta.txd"))
        );
        extract_img_entry(&removed, "alpha.dff", &root.join("removed-alpha.bin"))
            .fixture("alpha still present");
        assert!(extract_img_entry(&removed, "beta.txd", &root.join("x.bin")).is_err());

        // Existing outputs are never overwritten, and a corrupt directory is
        // refused rather than transformed.
        assert!(replace_img_entry(&source, "alpha.dff", &payload, &output).is_err());
        let corrupt = root.join("corrupt.img");
        let mut bytes = sample_img();
        bytes[HEADER_BYTES..HEADER_BYTES + U32_BYTES].copy_from_slice(&u32::MAX.to_le_bytes());
        fs::write(&corrupt, bytes).fixture("corrupt img");
        assert!(replace_img_entry(&corrupt, "alpha.dff", &payload, &root.join("x.img")).is_err());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn verifies_structure_and_reports_every_problem()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-img-verify-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("fixture");
        let path = root.join("gta3.img");
        fs::write(&path, sample_img()).fixture("img");
        let report = verify_img_archive(&path).fixture("verify");
        assert!(report.valid, "{report:?}");
        assert_eq!(report.entries, SAMPLE_ENTRY_COUNT as usize);
        assert!(report.out_of_bounds.is_empty());

        // Make the second entry overlap the first and reuse its name.
        let mut bytes = sample_img();
        let second = HEADER_BYTES + ENTRY_BYTES;
        bytes[second..second + U32_BYTES].copy_from_slice(&1u32.to_le_bytes());
        let mut name = [0u8; NAME_BYTES];
        name[..SAMPLE_NAME_BYTES].copy_from_slice(b"alpha.dff");
        bytes[second + ENTRY_NAME_AT..second + ENTRY_NAME_AT + NAME_BYTES].copy_from_slice(&name);
        fs::write(&path, &bytes).fixture("corrupt img");
        let report = verify_img_archive(&path).fixture("verify");
        assert!(!report.valid);
        assert_eq!(report.duplicate_names.len(), 1, "{report:?}");
        assert_eq!(report.overlaps.len(), 1, "{report:?}");
        assert_eq!(report.empty_names.len(), 0);

        // A data range beyond the file is reported, not stopped at.
        bytes[second..second + U32_BYTES].copy_from_slice(&u32::MAX.to_le_bytes());
        fs::write(&path, &bytes).fixture("out of bounds img");
        let report = verify_img_archive(&path).fixture("verify");
        assert!(!report.valid);
        assert_eq!(report.out_of_bounds.len(), 1, "{report:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn lists_entries_and_filters_names()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-img-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("fixture");
        let path = root.join("gta3.img");
        fs::write(&path, sample_img()).fixture("write img");
        let info = inspect_img_archive(&path, SAMPLE_LIMIT, None).fixture("inspect");
        assert_eq!(info.entries, SAMPLE_ENTRY_COUNT);
        assert_eq!(info.sample.len(), SAMPLE_ENTRY_COUNT as usize);
        assert_eq!(info.sample[0].name, "alpha.dff");
        assert_eq!(info.sample[0].bytes, SECTOR_BYTES);
        assert_eq!(info.sample[1].bytes, SAMPLE_ENTRY_BYTES);
        assert_eq!(info.out_of_bounds, 0);

        let filtered = inspect_img_archive(&path, SAMPLE_LIMIT, Some("BETA")).fixture("filter");
        assert_eq!(filtered.sample.len(), 1);
        assert_eq!(filtered.sample[0].name, "beta.txd");
        assert_eq!(filtered.matched, 1);
        assert_eq!(filtered.filter.as_deref(), Some("beta"));

        let limited = inspect_img_archive(&path, 1, None).fixture("limit");
        assert_eq!(limited.sample.len(), 1);
        assert_eq!(limited.listed, 1);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn sample_img() -> Vec<u8>
    {
        let entries = SAMPLE_ENTRY_COUNT;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(VER2_MAGIC);
        bytes.extend_from_slice(&entries.to_le_bytes());
        let mut entry = |offset: u32, sectors: u16, name: &str| {
            bytes.extend_from_slice(&offset.to_le_bytes());
            bytes.extend_from_slice(&sectors.to_le_bytes());
            bytes.extend_from_slice(&0u16.to_le_bytes());
            let mut raw = [0u8; NAME_BYTES];
            raw[..name.len()].copy_from_slice(name.as_bytes());
            bytes.extend_from_slice(&raw);
        };
        entry(1, 1, "alpha.dff");
        entry(SECOND_SECTOR, SAMPLE_SECTORS, "beta.txd");
        bytes.resize(SAMPLE_ARCHIVE_SECTORS * SECTOR_BYTES as usize, 0);
        bytes[SECTOR_BYTES as usize..SECTOR_BYTES as usize + SAMPLE_PAYLOAD_BYTES]
            .copy_from_slice(b"alpha-data");
        bytes[SECOND_SECTOR_START..SECOND_SECTOR_START + SAMPLE_PAYLOAD_BYTES]
            .copy_from_slice(b"beta-data!");
        return bytes;
    }
}
