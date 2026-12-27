//! ModLoader `modloader.ini` parsing, `[Folder.Config]` edits, priority
//! rendering and managed-profile text editing.

mod ini_reading;
mod folder_config;
mod priority_writer;
mod priorities;
mod log_summary;
mod sandbox_paths;
mod managed_profile;
mod stale_profiles;
mod load_rules;
mod loader_facts;

use std::collections::BTreeMap;

pub use self::ini_reading::{IniLookup, IniSection, ini_sections, ini_value_in_section};
pub use self::folder_config::{
    FolderConfigEdit, modloader_active_profile,
    modloader_priority_limit, set_folder_config_profile, set_folder_config_value,
};
pub use self::loader_facts::LoaderFacts;
pub use self::priority_writer::{MODLOADER_LEAST_LIMIT, render_modloader_priority_ini};
pub use self::priorities::{
    ModLoaderPriorities, parse_modloader_priorities,
    parse_modloader_priorities_for,
};
pub use self::log_summary::{MAX_LOG_LINES, MAX_MODLOADER_LOG_BYTES, ModLoaderLogSummary, parse_modloader_log};
pub use self::sandbox_paths::{
    SANDBOXED_ASSET_MIN_SEGMENTS, is_reserved_sandbox_folder, sandbox_virtual_asset_for,
};
pub use self::managed_profile::{
    ModLoaderManagedProfileRender, modloader_managed_profile_name,
    render_modloader_managed_profile,
};
pub use self::load_rules::{
    EXCLUSION_SETTING, LoadRules, LoadRulesQuery, ignore_section, include_section, load_rules,
};
pub use self::stale_profiles::{StaleManagedProfilePrune, prune_stale_managed_profiles_text};
