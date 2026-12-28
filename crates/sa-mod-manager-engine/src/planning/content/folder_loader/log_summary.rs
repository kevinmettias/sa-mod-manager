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
    /// Lines that read like warnings or errors but that the game's package
    /// says the loader writes on every healthy run, each with the reason.
    #[serde(default)]
    pub expected: Vec<ExpectedLoaderLine>,
}

/// A line the loader wrote that its package expects, and why.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub struct ExpectedLoaderLine
{
    pub line: String,
    pub why: String,
}

impl FolderLoaderLogSummary
{
    pub fn is_clean(&self) -> bool
    {
        return self.errors.is_empty() && self.warnings.is_empty();
    }

    /// Move each warning or error that one of `expected` (text the line
    /// contains, and why) accounts for into [`Self::expected`].
    pub fn set_aside_expected(&mut self, expected: &[(String, String)])
    {
        if expected.is_empty()
        {
            return;
        }
        let mut set_aside = Vec::new();
        for bucket in [&mut self.errors, &mut self.warnings]
        {
            bucket.retain(|line| {
                let Some((_, why)) = expected.iter().find(|(contains, _)| return line.contains(contains.as_str())) else
                {
                    return true;
                };
                set_aside.push(ExpectedLoaderLine { line: line.clone(), why: why.clone() });
                return false;
            });
        }
        self.expected.extend(set_aside);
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

/// Read and summarize the loader's log, if present, with the lines the game's
/// package expects on every healthy run set apart from its warnings.
pub fn read_folder_loader_log(game_root: &Path) -> Option<FolderLoaderLogSummary>
{
    let path = crate::workspace::folder_loader_layout(game_root)?.log?;
    // A loader may write its log in the system code page, with each mod folder's
    // name in it; read only as UTF-8, one Cyrillic name hid every error.
    let (text, _encoding) = read_text_any_encoding_capped(&path, MAX_LOADER_LOG_BYTES).ok()?;
    let mut summary = parse_folder_loader_log(game_root, &text);
    summary.set_aside_expected(&expected_lines_for(game_root, &path));
    return Some(summary);
}

/// What the game's package expects in the log at `log`: (text, why) pairs.
fn expected_lines_for(game_root: &Path, log: &Path) -> Vec<(String, String)>
{
    let relative = log
        .strip_prefix(game_root)
        .unwrap_or(log)
        .to_string_lossy()
        .replace('\\', "/");
    return crate::game::GameContext::resolve(game_root)
        .expected_log_lines()
        .into_iter()
        .filter(|spec| return spec.log.trim_matches('/').eq_ignore_ascii_case(relative.trim_matches('/')))
        .map(|spec| return (spec.contains, spec.why))
        .collect();
}
