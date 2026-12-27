//! On-disk cache of page scans, keyed by URL and scan pattern.

use sha2::{Digest, Sha256};
use super::{Path, PathBuf, state_directory, PageVersion, read_capped, MAX_CONTROL_FILE_BYTES, AppError, fs, write_text_atomic};

pub(super) const ASSET_SAMPLE_LIMIT: usize = 16;

/// The cache key includes the scan pattern: changing `--pattern` must not
/// reuse an entry captured with a different rule.
pub(crate) fn page_cache_path(
    game_root: &Path,
    url: &str,
    pattern: Option<&str>,
) -> PathBuf
{
    let key_source = format!("{url}\n{}", pattern.unwrap_or(""));
    let digest = Sha256::digest(key_source.as_bytes());
    let key = digest
        .iter()
        .take(ASSET_SAMPLE_LIMIT)
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    return state_directory(game_root)
        .join("update")
        .join("page-cache")
        .join(format!("{key}.json"));
}

pub(crate) fn read_page_cache(
    game_root: &Path,
    url: &str,
    pattern: Option<&str>,
) -> Option<PageVersion>
{
    let path = page_cache_path(game_root, url, pattern);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES).ok()?;
    let entry = serde_json::from_str::<PageVersion>(&text).ok()?;
    if entry.version.trim().is_empty()
    {
        return None;
    }
    return Some(entry);
}

pub(crate) fn write_page_cache(
    game_root: &Path,
    url: &str,
    pattern: Option<&str>,
    entry: &PageVersion,
) -> Result<(), AppError>
{
    let path = page_cache_path(game_root, url, pattern);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(entry)
        .map_err(|err| AppError::Tool(format!("serialize page cache: {err}")))?;
    return write_text_atomic(&path, &format!("{text}\n"));
}
