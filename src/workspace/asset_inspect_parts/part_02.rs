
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
