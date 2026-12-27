//! The loader's view of the content: its ini, folder priorities, log, cross-folder conflicts and the managed profile the manager writes.

use super::{Serialize, BTreeMap, Path, read_text_any_encoding_capped, MAX_CONTROL_FILE_BYTES, ContentEntry, BTreeSet};

/// Ask the plugin that reads the loader's config of the game at `game_root`.
fn invoke_modloader_ini(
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
        crate::capabilities::PluginOperation::ModloaderIni,
        &payload,
        game_root,
    )
    .ok();
}

mod loader_rules;
mod ini_reading;
mod folder_config;
mod priorities;
mod log_summary;
mod sandbox_paths;
mod conflicts;
mod priority_writer;
mod managed_profile;

pub(crate) use self::loader_rules::{LoaderProfiles, LoaderRules};
pub(crate) use self::ini_reading::read_modloader_ini;
pub(crate) use self::priorities::{
    ModLoaderPriorities, read_modloader_priorities, read_modloader_priorities_for_profile,
};
pub(crate) use self::log_summary::{ModLoaderLogSummary, read_modloader_log};
#[cfg(test)]
pub(crate) use self::log_summary::parse_modloader_log;
pub(crate) use self::sandbox_paths::LoaderFolders;
pub(crate) use self::conflicts::{ModLoaderConflict, is_mergeable_game_resource_file, modloader_conflicts};
pub(crate) use self::priority_writer::spread_priority;
pub(crate) use self::managed_profile::ModLoaderManagedProfileRender;
