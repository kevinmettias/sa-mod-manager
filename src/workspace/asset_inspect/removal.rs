//! Removing one entry into a derived archive, with every remaining entry compared against its source.

use std::io::{BufWriter, Write};
use super::{Serialize, Path, AppError, read_directory, find_entry, new_output_path, sha256_file, temporary_sibling, fs, HEADER_BYTES, ENTRY_BYTES, SECTOR_BYTES, U32_BYTES, VER2_MAGIC, copy_range, entry_range_sha256};
use super::layout::directory_padding;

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
        let entry_table_bytes = count
            .checked_mul(ENTRY_BYTES)
            .ok_or_else(|| AppError::Usage("derived IMG size overflow".to_string()))?;
        let directory_bytes = HEADER_BYTES
            .checked_add(entry_table_bytes)
            .ok_or_else(|| AppError::Usage("derived IMG size overflow".to_string()))?;
        let data_start_sectors = (directory_bytes as u64).div_ceil(SECTOR_BYTES);
        let mut directory = Vec::with_capacity(entry_table_bytes);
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
        let padding_bytes = directory_padding(data_start_sectors, directory.len())
            .ok_or_else(|| AppError::Usage("derived IMG size overflow".to_string()))?;
        writer.write_all(&vec![0u8; padding_bytes as usize])?;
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
