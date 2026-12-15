//! Adding or replacing one entry in a derived archive, with independent verification of the result.

use super::super::content_identity::sha256_bytes;
use std::io::{BufWriter, Write};
use super::{Serialize, AppError, NAME_BYTES, Path, read_directory, find_entry, ErrorContext, fs, SECTOR_BYTES, new_output_path, sha256_file, temporary_sibling, HEADER_BYTES, ENTRY_BYTES, U32_BYTES, ENTRY_STREAMING_AT, ENTRY_ARCHIVE_AT, ENTRY_NAME_AT, VER2_MAGIC, copy_range, read_entry_bytes, entry_range_sha256};
use super::layout::directory_padding;

pub(super) fn validate_new_name(name: &str) -> Result<(), AppError>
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
    // The zero bytes that fill the payload's last sector.
    let payload_padding = u64::from(sectors)
        .checked_mul(SECTOR_BYTES)
        .and_then(|whole_sectors| whole_sectors.checked_sub(payload_bytes.len() as u64))
        .ok_or_else(|| AppError::Usage("IMG replacement payload size overflow".to_string()))?;
    let payload_sha256 = sha256_bytes(&payload_bytes);
    let output = new_output_path(source, output)?;
    let source_sha256 = sha256_file(source)?;
    let temporary = temporary_sibling(&output);
    let count = entries
        .len()
        .checked_add(usize::from(!replaced))
        .ok_or_else(|| AppError::Usage("IMG directory size overflow".to_string()))?;
    let result = (|| -> Result<(), AppError> {
        let mut source_file = fs::File::open(source)?;
        let output_file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .with_context(|| format!("create derived IMG {}", temporary.display()))?;
        let mut writer = BufWriter::new(output_file);
        let entry_table_bytes = count
            .checked_mul(ENTRY_BYTES)
            .ok_or_else(|| AppError::Usage("IMG directory size overflow".to_string()))?;
        let directory_bytes = HEADER_BYTES
            .checked_add(entry_table_bytes)
            .ok_or_else(|| AppError::Usage("IMG directory size overflow".to_string()))?;
        let data_start_sectors = (directory_bytes as u64).div_ceil(SECTOR_BYTES);
        let mut directory = Vec::with_capacity(entry_table_bytes);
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
            let name_field = raw
                .get_mut(ENTRY_NAME_AT..)
                .and_then(|field| field.get_mut(..name.len()))
                .ok_or_else(|| {
                    AppError::Usage(format!("IMG entry name {name:?} does not fit the directory field"))
                })?;
            name_field.copy_from_slice(name.as_bytes());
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
        let padding_bytes = directory_padding(data_start_sectors, directory.len())
            .ok_or_else(|| AppError::Usage("derived IMG size overflow".to_string()))?;
        let mut padding = vec![0u8; padding_bytes as usize];
        writer.write_all(&padding)?;
        padding.clear();
        for entry in &entries
        {
            let is_target = entry.name.eq_ignore_ascii_case(&name);
            if is_target && replaced
            {
                writer.write_all(&payload_bytes)?;
                let mut zeros = vec![0u8; payload_padding as usize];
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
            writer.write_all(&vec![0u8; payload_padding as usize])?;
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
    if derived_entries.len() != count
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
    let (written_payload, written_padding) = target_bytes
        .split_at_checked(payload_bytes.len())
        .unwrap_or_default();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if Some(target_bytes.len()) != usize::from(sectors).checked_mul(SECTOR_BYTES as usize)
        || written_payload != payload_bytes.as_slice()
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || written_padding.iter().any(|byte| *byte != 0)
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
