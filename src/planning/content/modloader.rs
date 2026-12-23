//! `ModLoader`'s view of the content: its ini, folder priorities, log, cross-folder conflicts and the managed profile the manager writes.

use super::{Serialize, BTreeMap, Path, read_text_any_encoding_capped, MAX_CONTROL_FILE_BYTES, ContentEntry, BTreeSet, safe_name};

/// Invoke the package-declared `modloader_ini` plugin operation.
pub(crate) fn invoke_modloader_ini(
    action: &str,
    payload: &mut serde_json::Value,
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
        payload,
        Path::new("."),
    )
    .ok();
}

mod ini_reading;
mod folder_config;
mod priorities;
mod log_summary;
mod sandbox_paths;
mod conflicts;
mod priority_writer;
mod managed_profile;

pub(super) use self::ini_reading::{IniLookup, IniSection, ini_sections, ini_value_in_section};
pub(crate) use self::ini_reading::read_modloader_ini;
pub(crate) use self::folder_config::{modloader_active_profile, modloader_priority_limit, set_folder_config_profile};
pub(super) use self::folder_config::{FolderConfigEdit, set_folder_config_value};
#[cfg(test)]
pub(super) use self::priorities::MODLOADER_BUILTIN_DEFAULT_PRIORITY;
pub(crate) use self::priorities::{
    ModLoaderPriorities, parse_modloader_priorities_for, read_modloader_priorities,
    read_modloader_priorities_for_profile,
};
#[cfg(test)]
pub(crate) use self::priorities::parse_modloader_priorities;
pub(crate) use self::log_summary::{ModLoaderLogSummary, read_modloader_log};
#[cfg(test)]
pub(crate) use self::log_summary::parse_modloader_log;
pub(super) use self::sandbox_paths::{is_reserved_modloader_folder, modloader_folder};
pub(crate) use self::sandbox_paths::{modloader_folder_from_target, modloader_virtual_asset};
pub(crate) use self::conflicts::{ModLoaderConflict, is_mergeable_game_resource_file, modloader_conflicts};
pub(super) use self::priority_writer::MODLOADER_PRIORITY_PAIR_DIVISOR_I32;
pub(crate) use self::priority_writer::{render_modloader_priority_ini, spread_priority};
pub(crate) use self::managed_profile::{
    ModLoaderManagedProfileRender, modloader_managed_parent, modloader_managed_profile_name,
    render_modloader_managed_profile,
};
