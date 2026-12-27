use crate::prelude::*;

mod manifest;
mod deployment_paths;
mod link_count;
mod block_clone;
mod disk_space;
mod base_placement;
mod placement_steps;
mod overlay_placement;
mod archive_edits;
mod semantic_merges;
mod profile_patches;
mod folder_loader_activation;
mod folder_loader_refresh;
mod refresh_currency;
mod manager_overlay;
mod build;
mod staged_build;
mod rebuild;
mod deletion;
mod verification;
mod launch;
mod status;

pub(crate) use self::manifest::{CowEntry, CowStats, CowManifest};
use self::manifest::{relative_string, modified_unix, write_manifest_file, entry_key, recipe_digest, finalize_stats, read_manifest};
pub use self::deployment_paths::{active_environment_root, environment_root};
use self::deployment_paths::{deployment_directory, manifest_path, has_environment_hold};
pub(crate) use self::link_count::link_count;
use self::block_clone::{is_cloneable_file_block, is_clone_supported};
use self::disk_space::{disk_space_shortfall, free_space_bytes};
pub use self::base_placement::should_link;
use self::base_placement::{place_base_file, PlacementOptions, is_skipping_base_folder_loader, base_relative_key, base_entry, BaseEntryFacts};
use self::profile_patches::apply_environment_patches;
use self::folder_loader_activation::activate_environment_folder_loader;
pub use self::folder_loader_refresh::refresh_environment_folder_loader;
use self::refresh_currency::refresh_currency;
pub(crate) use self::manager_overlay::{EnvironmentOverlay, write_environment_overlay, remove_environment_overlay, environment_overlay_entry};
use self::manager_overlay::record_overlay_entry;
pub use self::build::{
    CowBuildReport, CowBuildOptions, build_environment_with_options,
    build_environment_with_options_and_progress,
};
pub use self::build::CowBuildProgress;
#[cfg(test)]
pub use self::build::build_environment;
use self::build::{EnvironmentBuild, ensure_environment_preflight};
use self::staged_build::build_environment_with_options_and_progress_locked;
pub use self::rebuild::{rebuild_environment, rebuild_environment_with_options, rebuild_environment_with_options_and_progress};
pub use self::deletion::delete_environment;
pub use self::verification::verify_environment;
pub use self::verification::{CowVerifyReport, verify_environment_fast};
pub use self::launch::{CowLaunchReport, LaunchWait, prepare_environment_for_launch, prepare_environment_for_launch_with_progress, is_environment_build_due, launch_environment, launch_environment_with_pid_hook};
pub use self::status::environment_status;
pub use self::status::CowStatus;
use self::status::{current_game_version, current_game_generation};
#[cfg(test)]
use self::status::version_identity;

#[cfg(test)]
mod tests;
