//! Expressing a run's load order and ignore lists as a profile of the game's priority loader, and selecting it at launch.

use super::{log_warn, ProfileModEntry, Path, fs, AppError, read_text_any_encoding_capped, MAX_CONTROL_FILE_BYTES, TextEncoding, read_priority_overrides, state_directory, encode_text_strict, CopyJournalContext, BTreeMap, BTreeSet, read_profile_json, read_mod_config_json, is_mod_config_deployable, ModConfigJson, ProfileRootOverride};

mod managed_profile;
mod priorities;
mod folder_order;
mod launch_argument;

pub use self::managed_profile::{FolderLoaderRender, render_profile_loader_config};
pub(super) use self::managed_profile::{FolderLoaderPriorityRunContext, write_folder_loader_priorities_for_run};
#[cfg(test)]
pub(super) use self::managed_profile::extract_ignore_files;
pub use self::priorities::mod_folders_of;
pub(super) use self::priorities::{FolderPriorities, apply_folder_overrides, mod_folder_priorities};
pub(super) use self::folder_order::solve_folder_order;
#[cfg(test)]
pub(super) use self::folder_order::{PriorityConstraint, solve_folder_order_with};
pub use self::launch_argument::add_folder_loader_profile_argument;
#[cfg(test)]
pub(super) use self::launch_argument::loader_run_profile;
