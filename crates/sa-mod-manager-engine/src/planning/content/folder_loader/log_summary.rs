//! The loader's log, summarized by the plugin that answers `loader_config`.

use super::{Path, read_text_any_encoding_capped};

pub(crate) const MAX_LOADER_LOG_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct FolderLoaderLogSummary
{
    pub version: Option<String>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub truncated: bool,
}

impl FolderLoaderLogSummary
{
    pub fn is_clean(&self) -> bool
    {
        return self.errors.is_empty() && self.warnings.is_empty();
    }
}

pub fn parse_folder_loader_log(game_root: &Path, text: &str) -> FolderLoaderLogSummary
{
    let payload = serde_json::json!({ "text": text });
    if let Some(response) = super::invoke_folder_loader_config(game_root, "parse_log", payload)
        && let Some(summary) = response.get("summary")
        && let Ok(parsed) = serde_json::from_value::<FolderLoaderLogSummary>(summary.clone())
    {
        return parsed;
    }
    return FolderLoaderLogSummary::default();
}

/// Read and summarize the loader's log, if present.
pub fn read_folder_loader_log(game_root: &Path) -> Option<FolderLoaderLogSummary>
{
    let path = crate::workspace::folder_loader_layout(game_root)?.log?;
    // A loader may write its log in the system code page, with each mod folder's
    // name in it; read only as UTF-8, one Cyrillic name hid every error.
    let (text, _encoding) = read_text_any_encoding_capped(&path, MAX_LOADER_LOG_BYTES).ok()?;
    return Some(parse_folder_loader_log(game_root, &text));
}
