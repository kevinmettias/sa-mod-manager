//! The loader's log, summarized by the plugin that answers `modloader_ini`.

use super::{Path, read_text_any_encoding_capped};

pub(crate) const MAX_LOADER_LOG_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct ModLoaderLogSummary
{
    pub(crate) version: Option<String>,
    pub(crate) errors: Vec<String>,
    pub(crate) warnings: Vec<String>,
    pub(crate) truncated: bool,
}

impl ModLoaderLogSummary
{
    pub(crate) fn is_clean(&self) -> bool
    {
        return self.errors.is_empty() && self.warnings.is_empty();
    }
}

pub(crate) fn parse_modloader_log(game_root: &Path, text: &str) -> ModLoaderLogSummary
{
    let payload = serde_json::json!({ "text": text });
    if let Some(response) = super::invoke_modloader_ini(game_root, "parse_log", payload)
        && let Some(summary) = response.get("summary")
        && let Ok(parsed) = serde_json::from_value::<ModLoaderLogSummary>(summary.clone())
    {
        return parsed;
    }
    return ModLoaderLogSummary::default();
}

/// Read and summarize the loader's log, if present.
pub(crate) fn read_modloader_log(game_root: &Path) -> Option<ModLoaderLogSummary>
{
    let path = crate::workspace::modloader_layout(game_root)?.log?;
    // A loader may write its log in the system code page, with each mod folder's
    // name in it; read only as UTF-8, one Cyrillic name hid every error.
    let (text, _encoding) = read_text_any_encoding_capped(&path, MAX_LOADER_LOG_BYTES).ok()?;
    return Some(parse_modloader_log(game_root, &text));
}
