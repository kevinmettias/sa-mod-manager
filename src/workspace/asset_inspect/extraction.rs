//! Extracting one entry's padded bytes to a derived file.

use std::io::{BufWriter, Write};
use super::{Serialize, Path, AppError, read_directory, find_entry, new_output_path, temporary_sibling, fs, copy_range, entry_range_sha256, sha256_file};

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
