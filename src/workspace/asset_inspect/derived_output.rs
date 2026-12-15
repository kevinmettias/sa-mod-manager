//! Choosing, staging and filling the derived output file a transformation writes instead of its source.

use std::io::{Read, Seek, SeekFrom, Write};
use super::{fs, AppError, COPY_BUFFER_BYTES, Path, PathBuf, OsStr, unix_now};

pub(super) fn copy_range(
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
        // Only the last chunk is shorter than the buffer, so shrinking it ends the loop.
        let take = remaining.min(buffer.len() as u64) as usize;
        buffer.truncate(take);
        source.read_exact(&mut buffer)?;
        output.write_all(&buffer)?;
        remaining = remaining.saturating_sub(take as u64);
    }
    return Ok(());
}

pub(super) fn new_output_path(source: &Path, output: &Path) -> Result<PathBuf, AppError>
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

pub(super) fn temporary_sibling(output: &Path) -> PathBuf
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
