//! Write-free planning for IMG transformations and read-back verification.

use crate::directory::{DirectoryEntry, find_entry, read_directory};
use crate::error::ImgError as AppError;
use crate::layout::{
    ENTRY_ARCHIVE_AT, ENTRY_BYTES, ENTRY_NAME_AT, ENTRY_STREAMING_AT, HEADER_BYTES, NAME_BYTES,
    SECTOR_BYTES, U32_BYTES, VER2_MAGIC, directory_padding,
};
use crate::prelude::*;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct PlanSegment
{
    pub kind: &'static str,
    pub offset: u64,
    pub length: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ArchivePlan
{
    pub prefix: Vec<u8>,
    pub segments: Vec<PlanSegment>,
    pub payload_bytes: u64,
    pub sectors: u16,
    pub replaced: bool,
    pub entries: u32,
    pub entry: String,
}

pub fn plan_extract(source: &Path, entry_name: &str) -> Result<(u64, u64, String), AppError>
{
    let (_, entries) = read_directory(source)?;
    let entry = find_entry(&entries, entry_name)?.ok_or_else(|| {
        AppError::Usage(format!("IMG {} has no entry named `{entry_name}`", source.display()))
    })?;
    return Ok((entry.data_offset(), entry.bytes(), entry.name.clone()));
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

pub fn plan_replace(
    source: &Path,
    entry_name: &str,
    payload_bytes: u64,
) -> Result<ArchivePlan, AppError>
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
    if payload_bytes == 0
    {
        return Err(AppError::Usage("IMG replacement payload is empty".to_string()));
    }
    let sectors = payload_bytes.div_ceil(SECTOR_BYTES);
    let sectors = u16::try_from(sectors).map_err(|err| {
        return AppError::Usage(format!(
            "IMG replacement payload is {sectors} sectors, above the 65535-sector entry limit: {err}"
        ));
    })?;
    let payload_padding = u64::from(sectors)
        .checked_mul(SECTOR_BYTES)
        .and_then(|whole| whole.checked_sub(payload_bytes))
        .ok_or_else(|| return AppError::Usage("IMG replacement payload size overflow".to_string()))?;
    let count = entries
        .len()
        .checked_add(usize::from(!replaced))
        .ok_or_else(|| return AppError::Usage("IMG directory size overflow".to_string()))?;
    let entry_table_bytes = count
        .checked_mul(ENTRY_BYTES)
        .ok_or_else(|| return AppError::Usage("IMG directory size overflow".to_string()))?;
    let directory_bytes = HEADER_BYTES
        .checked_add(entry_table_bytes)
        .ok_or_else(|| return AppError::Usage("IMG directory size overflow".to_string()))?;
    let data_start_sectors = (directory_bytes as u64).div_ceil(SECTOR_BYTES);
    let mut directory = Vec::with_capacity(entry_table_bytes);
    let mut cursor = data_start_sectors;
    let mut replacement_written = false;
    let mut segments = Vec::new();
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
            return AppError::Usage(format!(
                "derived IMG would exceed the 32-bit sector address space: {err}"
            ));
        })?;
        cursor = cursor
            .checked_add(entry_sectors)
            .ok_or_else(|| return AppError::Usage("derived IMG size overflow".to_string()))?;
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
        if is_target && replaced
        {
            segments.push(PlanSegment {
                kind: "payload",
                offset: 0,
                length: payload_bytes,
            });
            segments.push(PlanSegment {
                kind: "zero",
                offset: 0,
                length: payload_padding,
            });
        }
        else
        {
            segments.push(PlanSegment {
                kind: "source",
                offset: entry.data_offset(),
                length: entry.bytes(),
            });
        }
    }
    if !replaced
    {
        let offset = u32::try_from(cursor).map_err(|err| {
            return AppError::Usage(format!(
                "derived IMG would exceed the 32-bit sector address space: {err}"
            ));
        })?;
        let mut raw = [0u8; ENTRY_BYTES];
        raw[..U32_BYTES].copy_from_slice(&offset.to_le_bytes());
        raw[ENTRY_STREAMING_AT..ENTRY_ARCHIVE_AT].copy_from_slice(&0u16.to_le_bytes());
        raw[ENTRY_ARCHIVE_AT..ENTRY_NAME_AT].copy_from_slice(&sectors.to_le_bytes());
        let Some(field) = raw.get_mut(ENTRY_NAME_AT..) else
        {
            return Err(AppError::Usage("IMG directory entry overflow".to_string()));
        };
        let Some(destination) = field.get_mut(..name.len()) else
        {
            return Err(AppError::Usage(format!(
                "IMG entry name {name:?} does not fit the directory field"
            )));
        };
        destination.copy_from_slice(name.as_bytes());
        directory.extend_from_slice(&raw);
        segments.push(PlanSegment {
            kind: "payload",
            offset: 0,
            length: payload_bytes,
        });
        segments.push(PlanSegment {
            kind: "zero",
            offset: 0,
            length: payload_padding,
        });
    }
    if replaced && !replacement_written
    {
        return Err(AppError::Tool(
            "IMG target entry disappeared while laying out the derived directory".to_string(),
        ));
    }
    let count_u32 = u32::try_from(count)
        .map_err(|err| return AppError::Usage(format!("derived IMG entry count exceeds 32 bits: {err}")))?;
    let padding_bytes = directory_padding(data_start_sectors, directory.len())
        .ok_or_else(|| return AppError::Usage("derived IMG size overflow".to_string()))?;
    let mut prefix = Vec::with_capacity(HEADER_BYTES + directory.len() + padding_bytes as usize);
    prefix.extend_from_slice(VER2_MAGIC);
    prefix.extend_from_slice(&count_u32.to_le_bytes());
    prefix.extend_from_slice(&directory);
    prefix.resize(prefix.len().saturating_add(usize::try_from(padding_bytes).unwrap_or(0)), 0);
    return Ok(ArchivePlan {
        prefix,
        segments,
        payload_bytes,
        sectors,
        replaced,
        entries: count_u32,
        entry: name,
    });
}

pub fn plan_remove(source: &Path, entry_name: &str) -> Result<ArchivePlan, AppError>
{
    let (_, entries) = read_directory(source)?;
    let target = find_entry(&entries, entry_name)?.ok_or_else(|| {
        return AppError::Usage(format!("IMG {} has no entry named `{entry_name}`", source.display()));
    })?;
    let target_name = target.name.clone();
    let remaining: Vec<&DirectoryEntry> = entries
        .iter()
        .filter(|entry| !entry.name.eq_ignore_ascii_case(&target_name))
        .collect();
    let count = remaining.len();
    let entry_table_bytes = count
        .checked_mul(ENTRY_BYTES)
        .ok_or_else(|| return AppError::Usage("derived IMG size overflow".to_string()))?;
    let directory_bytes = HEADER_BYTES
        .checked_add(entry_table_bytes)
        .ok_or_else(|| return AppError::Usage("derived IMG size overflow".to_string()))?;
    let data_start_sectors = (directory_bytes as u64).div_ceil(SECTOR_BYTES);
    let mut directory = Vec::with_capacity(entry_table_bytes);
    let mut cursor = data_start_sectors;
    let mut segments = Vec::new();
    for entry in &remaining
    {
        let offset = u32::try_from(cursor).map_err(|err| {
            return AppError::Usage(format!(
                "derived IMG would exceed the 32-bit sector address space: {err}"
            ));
        })?;
        cursor = cursor
            .checked_add(entry.sectors())
            .ok_or_else(|| return AppError::Usage("derived IMG size overflow".to_string()))?;
        let mut raw = entry.raw;
        raw[..U32_BYTES].copy_from_slice(&offset.to_le_bytes());
        directory.extend_from_slice(&raw);
        segments.push(PlanSegment {
            kind: "source",
            offset: entry.data_offset(),
            length: entry.bytes(),
        });
    }
    let count_u32 = u32::try_from(count)
        .map_err(|err| return AppError::Usage(format!("derived IMG entry count exceeds 32 bits: {err}")))?;
    let padding_bytes = directory_padding(data_start_sectors, directory.len())
        .ok_or_else(|| return AppError::Usage("derived IMG size overflow".to_string()))?;
    let mut prefix = Vec::with_capacity(HEADER_BYTES + directory.len() + padding_bytes as usize);
    prefix.extend_from_slice(VER2_MAGIC);
    prefix.extend_from_slice(&count_u32.to_le_bytes());
    prefix.extend_from_slice(&directory);
    prefix.resize(prefix.len().saturating_add(usize::try_from(padding_bytes).unwrap_or(0)), 0);
    return Ok(ArchivePlan {
        prefix,
        segments,
        payload_bytes: 0,
        sectors: 0,
        replaced: false,
        entries: count_u32,
        entry: target_name,
    });
}

fn read_exact_at(file: &mut fs::File, offset: u64, length: u64) -> Result<Vec<u8>, AppError>
{
    use std::io::{Read, Seek, SeekFrom};
    file.seek(SeekFrom::Start(offset))?;
    let length = usize::try_from(length).map_err(|_| return AppError::Usage("entry is too large".to_string()))?;
    let mut bytes = vec![0u8; length];
    file.read_exact(&mut bytes)?;
    return Ok(bytes);
}

pub fn verify_replacement(
    source: &Path,
    output: &Path,
    target_entry: &str,
    payload_len: u64,
    payload_sha256: &str,
) -> Result<(), AppError>
{
    use sha2::Digest;
    let (_, source_entries) = read_directory(source)?;
    let (_, derived_entries) = read_directory(output)?;
    if derived_entries.len() != source_entries.len()
    {
        return Err(AppError::Tool(
            "derived IMG directory count does not match the expected layout".to_string(),
        ));
    }
    let Some(target) = find_entry(&derived_entries, target_entry)? else
    {
        return Err(AppError::Tool("derived IMG is missing the transformed entry".to_string()));
    };
    let mut file = fs::File::open(output)?;
    let bytes = read_exact_at(&mut file, target.data_offset(), target.bytes())?;
    let payload_len_usize = usize::try_from(payload_len)
        .map_err(|_| return AppError::Usage("payload is too large".to_string()))?;
    let (written_payload, written_padding) = bytes
        .split_at_checked(payload_len_usize)
        .unwrap_or_default();
    if bytes.len() as u64 != target.sectors().saturating_mul(SECTOR_BYTES)
        || sha2::Sha256::digest(written_payload)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
            != payload_sha256.trim_start_matches("sha256:")
        || written_padding.iter().any(|byte| *byte != 0)
    {
        return Err(AppError::Tool(
            "derived IMG target entry does not contain the replacement payload".to_string(),
        ));
    }
    for (before, after) in source_entries.iter().zip(derived_entries.iter())
    {
        if after.name.eq_ignore_ascii_case(target_entry)
        {
            continue;
        }
        if before.name != after.name
            || before.sectors() != after.sectors()
            || crate::entry_range::entry_range_sha256(source, before)? != crate::entry_range::entry_range_sha256(output, after)?
        {
            return Err(AppError::Tool(format!(
                "derived IMG did not preserve entry `{}`",
                before.name
            )));
        }
    }
    return Ok(());
}

pub fn verify_removal(
    source: &Path,
    output: &Path,
    target_entry: &str,
) -> Result<(), AppError>
{
    let (_, source_entries) = read_directory(source)?;
    let (_, derived_entries) = read_directory(output)?;
    let remaining: Vec<&DirectoryEntry> = source_entries
        .iter()
        .filter(|entry| !entry.name.eq_ignore_ascii_case(target_entry))
        .collect();
    if derived_entries.len() != remaining.len()
        || find_entry(&derived_entries, target_entry)?.is_some()
    {
        return Err(AppError::Tool(
            "derived IMG did not remove exactly the requested entry".to_string(),
        ));
    }
    for (before, after) in remaining.iter().zip(derived_entries.iter())
    {
        if before.name != after.name
            || before.sectors() != after.sectors()
            || crate::entry_range::entry_range_sha256(source, before)? != crate::entry_range::entry_range_sha256(output, after)?
        {
            return Err(AppError::Tool(format!(
                "derived IMG did not preserve entry `{}`",
                before.name
            )));
        }
    }
    return Ok(());
}
