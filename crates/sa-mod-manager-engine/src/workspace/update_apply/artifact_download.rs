//! Fetches the exact archive an approved plan reviewed, reusing a matching earlier download.

use super::{Path, UpdatePlanItem, PathBuf, AppError, state_directory, safe_name, fs, sha256_file};

const DISK_RESERVE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// Fetch the exact artifact the plan reviewed. The update cache is deliberately
/// not consulted: a later check that discovers a newer release must not change
/// what an already-approved plan installs. Returns `None` when the plan has no
/// direct URL, so the caller reports a manual download instead.
pub(super) fn plan_download(
    game_root: &Path,
    item: &UpdatePlanItem,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    progress: Option<&dyn Fn(u64, Option<u64>)>,
) -> Result<Option<PathBuf>, AppError>
{
    let Some(url) = item
        .download.url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty())
    else {
        return Ok(None);
    };
    let name = item
        .download.name
        .as_deref()
        .and_then(|name| std::path::Path::new(name).file_name())
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("update-archive.zip");
    let directory = state_directory(game_root)
        .join("downloads")
        .join("updates")
        .join(safe_name(&item.mod_id));
    fs::create_dir_all(&directory)?;
    let destination = directory.join(name);
    // Reuse a previous download only when it matches the plan's identity.
    if destination.is_file()
        && let Some(expected) = item.download.sha256.as_deref()
    {
        let expected = expected
            .trim()
            .strip_prefix("sha256:")
            .unwrap_or(expected)
            .to_ascii_lowercase();
        let actual = sha256_file(&destination).unwrap_or_default();
        let actual = actual
            .strip_prefix("sha256:")
            .unwrap_or(&actual)
            .to_ascii_lowercase();
        if actual == expected
        {
            return Ok(Some(destination));
        }
    }
    match progress
    {
        Some(callback) =>
        {
            let mut on_bytes = |update: super::super::update_provider::DownloadProgress| {
                callback(update.received, update.total);
            };
            super::super::update_provider::download_asset_with_progress(
                super::super::update_provider::DownloadRequest {
                    url,
                    destination: &destination,
                    expected_sha256: item.download.sha256.as_deref(),
                    max_bytes: DISK_RESERVE_BYTES,
                },
                &mut on_bytes,
            )?;
        }
        None =>
        {
            super::super::update_provider::download_asset(
                url,
                &destination,
                item.download.sha256.as_deref(),
                DISK_RESERVE_BYTES,
            )?;
        }
    }
    return Ok(Some(destination));
}
