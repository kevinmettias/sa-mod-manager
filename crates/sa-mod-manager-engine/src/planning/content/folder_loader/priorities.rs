//! The priorities of the loader's mod folders, read through its config plugin.

use super::{LoaderRules, Path, read_folder_loader_config};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub struct FolderLoaderPriorities
{
    pub default: i32,
    pub(crate) by_folder: BTreeMap<String, i32>,
}

impl FolderLoaderPriorities
{
    pub fn for_folder(&self, folder: &str) -> i32
    {
        return self
            .by_folder
            .get(&folder.to_ascii_lowercase())
            .copied()
            .unwrap_or(self.default);
    }

    /// The same with the priorities that the user gave some folders.
    #[must_use]
    pub fn with_changes(&self, changed: &BTreeMap<String, i32>) -> Self
    {
        let mut by_folder = self.by_folder.clone();
        by_folder.extend(changed.iter().map(|(folder, priority)| return (folder.to_ascii_lowercase(), *priority)));
        return Self { default: self.default, by_folder };
    }
}

impl LoaderRules
{
    /// The priorities `text` gives in the profile it puts in use.
    pub(crate) fn parse_priorities(&self, text: &str) -> FolderLoaderPriorities
    {
        return self.priorities_answered("parse_priorities", serde_json::json!({ "text": text }));
    }

    /// The priorities `text` gives in `profile`.
    pub(crate) fn parse_priorities_for(&self, text: &str, profile: &str) -> FolderLoaderPriorities
    {
        return self.priorities_answered(
            "parse_priorities_for",
            serde_json::json!({ "text": text, "profile": profile }),
        );
    }

    fn priorities_answered(&self, action: &str, payload: serde_json::Value) -> FolderLoaderPriorities
    {
        return self
            .ask(action, payload)
            .and_then(|response| return serde_json::from_value(response.get("priorities")?.clone()).ok())
            .unwrap_or_else(|| {
                return FolderLoaderPriorities { default: self.scale().default, by_folder: BTreeMap::new() };
            });
    }
}

/// The priorities the game applies when it is started without the program: those
/// of the profile its loader config puts in use. `None` without such a config.
pub fn read_folder_loader_priorities(game_root: &Path) -> Option<FolderLoaderPriorities>
{
    let text = read_folder_loader_config(game_root)?;
    return Some(LoaderRules::of_game(game_root).parse_priorities(&text));
}

/// The priorities a manager profile's runs see: those of its own profile in the
/// loader config, once a run wrote one, otherwise those of the profile in use.
pub fn read_folder_loader_priorities_for_profile(
    game_root: &Path,
    profile_name: &str,
) -> Option<FolderLoaderPriorities>
{
    let text = read_folder_loader_config(game_root)?;
    let rules = LoaderRules::of_game(game_root);
    let written = rules.profiles().and_then(|profiles| {
        let managed = profiles.managed_name(profile_name);
        let prefix = profiles.section_prefix_of(&managed).to_ascii_lowercase();
        return rules
            .ini_sections(&text)
            .iter()
            .any(|section| return section.name.to_ascii_lowercase().starts_with(&prefix))
            .then_some(managed);
    });
    return Some(match written
    {
        Some(managed) => rules.parse_priorities_for(&text, &managed),
        None => rules.parse_priorities(&text),
    });
}
