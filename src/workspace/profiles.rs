use crate::prelude::*;

mod listing;
mod json_file;
mod mod_addition;
mod companions;
mod file_patterns;
mod show;
mod active_selection;
mod launch_settings;
mod root_overrides;
mod display_text;
mod lifecycle;
mod folder_priority;

pub(crate) use self::listing::list_profiles;
pub(crate) use self::json_file::{write_profile_json, write_profile_json_file, load_profile_for_edit};
use self::json_file::profile_json_path;
pub(crate) use self::mod_addition::add_mod_to_profile_json;
use self::companions::{copy_profile_companions, retire_profile_companions};
pub(crate) use self::file_patterns::{set_profile_ignore_file, set_profile_skip_file, set_profile_winner};
pub(crate) use self::show::show_profile_json;
pub(crate) use self::active_selection::{read_active_profile, set_active_profile};
pub(crate) use self::launch_settings::{profile_variant, launch_variant, set_profile_variant, set_profile_launch_executable, profile_launch_executable, profile_launch_settings, set_profile_launch_args};
pub(crate) use self::root_overrides::{set_profile_root_override, deployable_root_target, set_profile_root_target, ProfileRootSelector, ProfileRootEnabledState};
pub(crate) use self::display_text::{read_profile_display, set_profile_display};
pub(crate) use self::lifecycle::{create_profile, copy_profile, ProfileCopyRequest, ProfileRenameRequest, rename_profile, delete_profile};
pub(crate) use self::folder_priority::{set_profile_folder_priority, PinReach};

#[cfg(test)]
mod tests;
