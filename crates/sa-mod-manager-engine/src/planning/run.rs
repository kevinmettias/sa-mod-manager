use crate::prelude::*;

mod prepare;
mod abandoned_runs;

pub use self::abandoned_runs::recover_abandoned_runs;

pub use self::prepare::PrepareRunOptions;
pub use self::prepare::PrepareRunReport;
pub use self::prepare::prepare_run;
pub use self::deployment_plan::validate_deployment_plan;

mod deployment_plan;
mod managed_launch;
mod materialization;
mod semantic_merges;
mod profile_patches;
mod mod_copy;
mod winner_claims;
mod skip_files;
mod folder_loader;

#[cfg(test)]
pub(crate) use self::materialization::materialize_profile_for_run;
pub use self::materialization::materialize_profile_for_run_preflighted_with_force;
#[cfg(test)]
use self::materialization::{CRASH_AFTER_COPY, FAIL_AFTER_COPY};
pub use self::profile_patches::render_profile_patch;
use self::profile_patches::apply_profile_patches_for_run;
pub use self::mod_copy::is_mod_config_deployable;
use self::mod_copy::{RunPaths, RunRules, apply_profile_mods_for_run, settle_save_names_for_run};
pub(super) use self::winner_claims::winner_provided_destinations;
use self::winner_claims::WinnerRules;
pub(super) use self::skip_files::profile_skip_files;
pub use self::folder_loader::{
    FolderLoaderRender, add_folder_loader_profile_argument, mod_folders_of, render_profile_loader_config,
};
use self::folder_loader::{FolderLoaderPriorityRunContext, write_folder_loader_priorities_for_run};
#[cfg(test)]
use self::folder_loader::{
    PriorityConstraint, extract_ignore_files, loader_run_profile, solve_folder_order_with,
};

#[cfg(test)]
mod tests;
