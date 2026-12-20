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
mod folder_order;

use std::collections::BTreeMap;

pub use self::ini_reading::{IniLookup, IniSection, ini_sections, ini_value_in_section};
pub use self::folder_config::{
    FolderConfigEdit, MODLOADER_DEFAULT_PRIORITY_LIMIT, modloader_active_profile,
    modloader_priority_limit, set_folder_config_profile, set_folder_config_value,
};
pub use self::priority_writer::{
    MODLOADER_PRIORITY_MIN, MODLOADER_PRIORITY_PAIR_DIVISOR_I32,
    MODLOADER_PRIORITY_PAIR_DIVISOR_I64, render_modloader_priority_ini, spread_priority,
};
pub use self::priorities::{
    MODLOADER_BUILTIN_DEFAULT_PRIORITY, ModLoaderPriorities, parse_modloader_priorities,
    parse_modloader_priorities_for,
};
pub use self::log_summary::{MAX_LOG_LINES, MAX_MODLOADER_LOG_BYTES, ModLoaderLogSummary, parse_modloader_log};
pub use self::sandbox_paths::{
    SANDBOXED_ASSET_MIN_SEGMENTS, is_reserved_modloader_folder, is_streamed_by_name,
    modloader_folder, modloader_folder_from_target, modloader_virtual_asset,
};
pub use self::managed_profile::{
    ModLoaderManagedProfileRender, modloader_managed_parent, modloader_managed_profile_name,
    render_modloader_managed_profile,
};
pub use self::folder_order::{PriorityConstraint, solve_folder_order_with};
pub use self::stale_profiles::{StaleManagedProfilePrune, prune_stale_managed_profiles_text};
