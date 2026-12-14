//! Extracting a .7z or .rar through 7-Zip and refusing the links it materializes.

use super::{Path, ExtractBudget, AppError, find_seven_zip, missing_7zip_error_for_package, seven_zip_preflight, fs, Tool, archive_password, seven_zip_extract_error, find_reparse_points};

pub(super) fn extract_with_seven_zip(
    package: &Path,
    target: &Path,
    budget: &ExtractBudget,
) -> Result<(), AppError>
{
    let seven_zip = find_seven_zip().ok_or_else(|| missing_7zip_error_for_package(package))?;
    // The external extractor gives no per-entry hook, so the containment and
    // zip-bomb guarantees the native path enforces inline are made here from the
    // archive listing *before* `7z x` writes anything: reject path-traversal
    // entries and charge declared sizes against the shared budget so a classic
    // decompression bomb is refused before it ever reaches disk.
    seven_zip_preflight(&seven_zip, package, budget)?;
    fs::create_dir_all(target)?;
    let output = Tool::new(&seven_zip)
        .env("LC_ALL", "C") // prefer stable, English tool messages regardless of system locale
        .arg("x")
        .arg("-y")
        .arg(format!("-o{}", target.display()))
        .arg(format!("-p{}", archive_password().unwrap_or_default()))
        .arg("--")
        .arg(package)
        .output()?;
    if !output.status.success()
    {
        return Err(seven_zip_extract_error(package, &output.stderr));
    }
    reject_reparse_points(target)?;
    return Ok(());
}

/// 7-Zip has no per-entry hook for symlinks/reparse points. After extraction,
/// reject and remove any link entry so a hostile archive cannot make later
/// manager writes escape the game folder.
pub(super) fn reject_reparse_points(root: &Path) -> Result<(), AppError>
{
    let found = find_reparse_points(root)?;
    if found.is_empty()
    {
        return Ok(());
    }
    for path in &found
    {
        if path.is_dir()
        {
            let _ = fs::remove_dir_all(path);
        }
        else
        {
            let _ = fs::remove_file(path);
        }
    }
    return Err(AppError::Tool(format!(
        "archive extracted {} reparse point(s) (symlink/junction); removed them and refused the package: {}",
        found.len(),
        found
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    )));
}
