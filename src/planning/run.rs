use crate::prelude::*;

mod prepare;
mod abandoned_runs;

pub(crate) use self::abandoned_runs::recover_abandoned_runs;

pub(crate) use self::prepare::PrepareRunOptions;
pub(crate) use self::prepare::PrepareRunReport;
pub(crate) use self::prepare::prepare_run;
pub(crate) use self::deployment_plan::validate_deployment_plan;

mod deployment_plan;
mod managed_launch;
mod materialization;
mod semantic_merges;
mod profile_patches;
mod mod_copy;
mod winner_claims;
mod skip_files;
mod modloader;

#[cfg(test)]
pub(crate) use self::materialization::materialize_profile_for_run;
pub(crate) use self::materialization::materialize_profile_for_run_preflighted_with_force;
#[cfg(test)]
use self::materialization::{CRASH_AFTER_COPY, FAIL_AFTER_COPY};
pub(crate) use self::profile_patches::render_profile_patch;
use self::profile_patches::apply_profile_patches_for_run;
pub(crate) use self::mod_copy::is_mod_config_deployable;
use self::mod_copy::{RunPaths, RunRules, apply_profile_mods_for_run, settle_save_names_for_run};
pub(super) use self::winner_claims::winner_provided_destinations;
use self::winner_claims::WinnerRules;
pub(super) use self::skip_files::profile_skip_files;
pub(crate) use self::modloader::{
    ModloaderRender, add_modloader_profile_argument, modloader_folders_of, render_profile_modloader_ini,
};
use self::modloader::{ModLoaderPriorityRunContext, write_modloader_priorities_for_run};
#[cfg(test)]
use self::modloader::{
    PriorityConstraint, extract_ignore_files, modloader_run_profile, should_launch_args_select_modloader_mode,
    solve_folder_order_with,
};
#[cfg(test)]
use super::content::modloader_priority_limit;

#[cfg(test)]
mod tests;
