//! Expressing a run's load order and ignore lists as a manager-owned `ModLoader` profile, and selecting it at launch.

use super::{log_warn, ProfileModEntry, Path, fs, AppError, read_text_any_encoding_capped, MAX_CONTROL_FILE_BYTES, TextEncoding, read_modloader_overrides, state_directory, encode_text_strict, CopyJournalContext, BTreeMap, BTreeSet, read_profile_json, read_mod_config_json, is_mod_config_deployable, ModConfigJson, ProfileRootOverride};

mod managed_profile;
mod priorities;
mod folder_order;
mod launch_argument;

pub(crate) use self::managed_profile::{ModloaderRender, render_profile_modloader_ini};
pub(super) use self::managed_profile::{ModLoaderPriorityRunContext, write_modloader_priorities_for_run};
#[cfg(test)]
pub(super) use self::managed_profile::extract_ignore_files;
pub(crate) use self::priorities::modloader_folders_of;
pub(super) use self::priorities::{FolderPriorities, apply_folder_overrides, modloader_folder_priorities};
pub(super) use self::folder_order::solve_folder_order;
#[cfg(test)]
pub(super) use self::folder_order::{PriorityConstraint, solve_folder_order_with};
pub(crate) use self::launch_argument::add_modloader_profile_argument;
#[cfg(test)]
pub(super) use self::launch_argument::{modloader_run_profile, should_launch_args_select_modloader_mode};
