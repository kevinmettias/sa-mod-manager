//! The loader's view of the content: its ini, folder priorities, log, cross-folder conflicts and the managed profile the manager writes.

use super::{Serialize, BTreeMap, Path, read_text_any_encoding_capped, MAX_CONTROL_FILE_BYTES, ContentEntry, BTreeSet};

/// Ask the plugin that reads the loader's config of the game at `game_root`.
fn invoke_folder_loader_config(
    game_root: &Path,
    action: &str,
    mut payload: serde_json::Value,
) -> Option<serde_json::Value>
{
    if let Some(object) = payload.as_object_mut()
    {
        object.insert(
            "action".to_string(),
            serde_json::Value::String(action.to_string()),
        );
    }
    return crate::capabilities::invoke_package_plugin(
        crate::capabilities::PluginOperation::LoaderConfig,
        &payload,
        game_root,
    )
    .ok();
}

mod load_rules;
mod loader_rules;
mod ini_reading;
mod folder_config;
mod priorities;
mod log_summary;
mod sandbox_paths;
mod conflicts;
mod priority_writer;
mod managed_profile;

pub(crate) use self::load_rules::RulesOf;
pub use self::loader_rules::{LoaderProfiles, LoaderRules};
pub use self::ini_reading::read_folder_loader_config;
pub use self::priorities::{
    FolderLoaderPriorities, read_folder_loader_priorities, read_folder_loader_priorities_for_profile,
};
pub use self::log_summary::{ExpectedLoaderLine, FolderLoaderLogSummary, read_folder_loader_log};
#[cfg(test)]
pub use self::log_summary::parse_folder_loader_log;
pub use self::sandbox_paths::LoaderFolders;
pub use self::conflicts::{FolderLoaderConflict, loader_conflicts};
pub use self::conflicts::is_mergeable_game_resource_file;
pub use self::priority_writer::spread_priority;
pub use self::managed_profile::FolderLoaderManagedProfileRender;
