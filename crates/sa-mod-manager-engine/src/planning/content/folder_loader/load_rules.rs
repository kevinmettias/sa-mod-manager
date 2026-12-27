//! Which mod folders the loader skips, answered by the plugin that reads its
//! config: only that plugin knows the loader's settings and how they combine.

use super::LoaderProfiles;

/// Whose rules are asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RulesOf
{
    /// The profile the loader runs with.
    Active,
    /// The profile that one inherits, where the inheriting one gives every
    /// folder a number of its own.
    Parent,
}

/// What the loader does with the folders it was asked about. Without an answer
/// nothing is skipped, and nothing is said about it.
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub(crate) struct FolderLoadRules
{
    /// Only the folders the profile names load.
    pub(crate) excluding: bool,
    /// The folders the loader skips, spelled as they were asked about.
    pub(crate) skipped: Vec<String>,
    /// The entries of the config, as written, that skip them.
    pub(crate) ignoring_entries: Vec<String>,
    /// The files the profile ignores in every folder.
    pub(crate) ignore_files: Vec<String>,
    /// How the config spells the setting behind `excluding`.
    pub(crate) exclusion_setting: String,
    /// The section that names the folders to load, and the one to skip.
    pub(crate) include_section: String,
    pub(crate) ignore_section: String,
}

impl FolderLoadRules
{
    pub(crate) fn skips(&self, folder: &str) -> bool
    {
        return self.skipped.iter().any(|skipped| return skipped.eq_ignore_ascii_case(folder));
    }
}

impl LoaderProfiles<'_>
{
    /// The rules `profile` of the config `ini` applies to `folders`.
    pub(crate) fn load_rules(&self, ini: &str, profile: &str, of: RulesOf, folders: &[String]) -> FolderLoadRules
    {
        let payload = serde_json::json!({
            "text": ini,
            "profile": profile,
            "as_parent": of == RulesOf::Parent,
            "folders": folders,
        });
        return self
            .rules
            .ask("load_rules", payload)
            .and_then(|response| return serde_json::from_value(response).ok())
            .unwrap_or_default();
    }
}
