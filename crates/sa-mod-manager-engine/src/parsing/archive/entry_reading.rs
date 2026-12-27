//! Reading or extracting one entry of a package (folder, native zip or 7-Zip) without unpacking the whole package.

use std::io::Read;
use super::{log_warn, Path, ExtractBudget, AppError, path_from_package_root, fs, io, is_native_zip_supported, open_zip, zip_entry_index, zip_entry_error, find_seven_zip, missing_7zip_error_for_package, Tool, archive_password, seven_zip_extract_error, archive_backend, ArchiveBackend};

/// Extract one archive entry to a standalone file so it can be listed again.
/// Used by deep analysis, which inspects nested archives without unpacking the
/// whole package; the destination stays inside a caller-owned temp directory.
pub(crate) fn extract_archive_entry_to_file(
    package: &Path,
    entry_path: &str,
    destination: &Path,
    budget: &ExtractBudget,
) -> Result<(), AppError>
{
    if package.is_dir()
    {
        let source = package.join(path_from_package_root(entry_path)?);
        let mut input = fs::File::open(&source)?;
        let mut out = fs::File::create(destination)?;
        let limit = budget.remaining_bytes().saturating_add(1);
        let written = io::copy(&mut std::io::Read::by_ref(&mut input).take(limit), &mut out)?;
        budget.take_bytes(written, package)?;
        return Ok(());
    }
    if is_native_zip_supported(package)
    {
        let mut archive = open_zip(package)?;
        let index = zip_entry_index(&mut archive, entry_path)
            .ok_or_else(|| zip_entry_error(package, &zip::result::ZipError::FileNotFound))?;
        let mut entry = archive
            .by_index(index)
            .map_err(|err| zip_entry_error(package, &err))?;
        let mut out = fs::File::create(destination)?;
        let limit = budget.remaining_bytes().saturating_add(1);
        let written = io::copy(&mut entry.by_ref().take(limit), &mut out)?;
        budget.take_bytes(written, package)?;
        return Ok(());
    }

    let seven_zip = find_seven_zip().ok_or_else(|| missing_7zip_error_for_package(package))?;
    let mut child = Tool::new(seven_zip)
        .arg("e")
        .arg("-so")
        .arg(format!("-p{}", archive_password().unwrap_or_default()))
        // `--` ends switch parsing: an archive or entry named `-=README=-.txt`
        // is a name, not an unsupported switch.
        .arg("--")
        .arg(package)
        .arg(entry_path)
        .spawn()?;
    let mut out = fs::File::create(destination)?;
    let limit = budget.remaining_bytes().saturating_add(1);
    let written = match child.stdout.take()
    {
        Some(stdout) => io::copy(&mut stdout.take(limit), &mut out)?,
        None => 0,
    };
    budget.take_bytes(written, package)?;
    let output = child.wait_with_output()?;
    if !output.status.success()
    {
        return Err(seven_zip_extract_error(package, &output.stderr));
    }
    return Ok(());
}

pub(crate) fn read_package_text_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<String>, AppError>
{
    if package.is_dir()
    {
        return read_folder_text_file(package, entry_path, max_bytes);
    }
    if archive_backend(package) == ArchiveBackend::NativeZip
    {
        return read_zip_text_file(package, entry_path, max_bytes);
    }
    return read_external_archive_text_file(package, entry_path, max_bytes);
}

/// Binary variant of [`read_package_text_file`] for formats that must not be
/// decoded as text (plugin headers, save metadata tables).
pub(crate) fn read_package_bytes_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<Vec<u8>>, AppError>
{
    if package.is_dir()
    {
        return read_folder_bytes_file(package, entry_path, max_bytes);
    }
    if archive_backend(package) == ArchiveBackend::NativeZip
    {
        return read_zip_bytes_file(package, entry_path, max_bytes);
    }
    return read_external_archive_bytes_file(package, entry_path, max_bytes);
}

pub(super) fn read_folder_text_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<String>, AppError>
{
    let Some(bytes) = read_folder_bytes_file(package, entry_path, max_bytes)? else {
        return Ok(None);
    };
    return Ok(Some(text_from_bytes(&bytes, max_bytes)));
}

pub(crate) fn read_folder_bytes_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<Vec<u8>>, AppError>
{
    let rel = path_from_package_root(entry_path)?;
    let path = package.join(rel);
    if !path.exists() || !path.is_file()
    {
        return Ok(None);
    }
    // Read only up to the cap rather than the whole file, which may be large.
    let file = fs::File::open(&path)?;
    let mut bytes = Vec::new();
    file.take(max_bytes as u64).read_to_end(&mut bytes)?;
    return Ok(Some(bytes));
}

pub(super) fn read_zip_text_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<String>, AppError>
{
    let Some(bytes) = read_zip_bytes_file(package, entry_path, max_bytes)? else {
        return Ok(None);
    };
    return Ok(Some(text_from_bytes(&bytes, max_bytes)));
}

pub(super) fn read_zip_bytes_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<Vec<u8>>, AppError>
{
    let file = fs::File::open(package)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        AppError::Tool(format!("failed to read zip {}: {err}", package.display()))
    })?;
    let Some(index) = zip_entry_index(&mut archive, entry_path) else {
        return Ok(None);
    };
    let mut entry = match archive.by_index(index) {
        Ok(entry) => entry,
        Err(_) => return Ok(None),
    };
    if entry.is_dir()
    {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    let limit = max_bytes.saturating_add(1) as u64;
    entry.by_ref().take(limit).read_to_end(&mut bytes)?;
    return Ok(Some(bytes));
}

pub(super) fn read_external_archive_text_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<String>, AppError>
{
    let Some(bytes) = read_external_archive_bytes_file(package, entry_path, max_bytes)? else {
        return Ok(None);
    };
    return Ok(Some(text_from_bytes(&bytes, max_bytes)));
}

pub(super) fn read_external_archive_bytes_file(
    package: &Path,
    entry_path: &str,
    max_bytes: usize,
) -> Result<Option<Vec<u8>>, AppError>
{
    let seven_zip = find_seven_zip().ok_or_else(|| missing_7zip_error_for_package(package))?;
    let mut child = Tool::new(seven_zip)
        .arg("e")
        .arg("-so")
        .arg(format!("-p{}", archive_password().unwrap_or_default()))
        // `--` ends switch parsing: `-=README=-.txt` is a name, not a switch.
        .arg("--")
        .arg(package)
        .arg(entry_path)
        .stderr_null()
        .spawn()?;

    // Read only up to the cap; closing the pipe and killing 7-Zip afterward means
    // we never buffer a whole (possibly multi-MB) extracted file just to keep a
    // small README window.
    let mut buffer = Vec::new();
    if let Some(mut stdout) = child.stdout.take()
    {
        stdout
            .by_ref()
            .take(max_bytes as u64)
            .read_to_end(&mut buffer)?;
    }
    if let Err(err) = child.kill()
    {
        log_warn!("could not stop 7-Zip preview process: {err}");
    }
    if let Err(err) = child.wait()
    {
        log_warn!("could not wait for 7-Zip preview process: {err}");
    }

    return if buffer.is_empty()
    {
        Ok(None)
    }
    else
    {
        Ok(Some(buffer))
    };
}

pub(super) fn text_from_bytes(bytes: &[u8], max_bytes: usize) -> String
{
    let head = bytes.get(..max_bytes).unwrap_or(bytes);
    return crate::parsing::decode_document_text(head);
}
