//! Files enabled mods leave to be applied by hand (external-tool steps and runtime layers), their collisions and the user's recorded choices.

use super::{Serialize, Path, AppError, state_directory, read_profile_json, BTreeMap, ManualPayload, read_mod_config_json, BTreeSet, is_uninstall_path, normalize_path, MIN_PROVIDERS_FOR_CONFLICT, inspect_oiv_package, oiv_target_label, indexed_mods, build_content_index, path_from_package_root, collect_files_recursive, load_profile_for_edit, write_profile_json, ProfileJson};

mod path_collisions;
mod declared_targets;
mod cross_kind_collisions;
mod bootstrap_collisions;
mod choices;
mod suggestions;

pub(crate) use self::path_collisions::collect_manual_step_collisions;
#[cfg(test)]
pub(super) use self::path_collisions::manual_step_collisions_from;
pub(crate) use self::declared_targets::ManualStepTarget;
pub(crate) use self::declared_targets::ManualStepTargetReport;
pub(crate) use self::declared_targets::collect_manual_step_targets;
pub(crate) use self::declared_targets::collect_manual_step_inventory;
#[cfg(test)]
pub(super) use self::declared_targets::{SingleProviderFilter, manual_step_targets_from, apply_step_choices};
pub(crate) use self::cross_kind_collisions::CrossKindCollision;
pub(crate) use self::cross_kind_collisions::collect_cross_kind_collisions;
#[cfg(test)]
pub(super) use self::cross_kind_collisions::{cross_kind_collisions_from, apply_cross_kind_choices};
pub(crate) use self::bootstrap_collisions::BootstrapCollision;
pub(crate) use self::bootstrap_collisions::collect_bootstrap_collisions;
#[cfg(test)]
pub(super) use self::bootstrap_collisions::{bootstrap_collisions_from, apply_bootstrap_choices};
pub(crate) use self::choices::set_step_choice;
pub(crate) use self::choices::clear_step_choice;
pub(super) use self::choices::chosen_provider;
pub(super) use self::choices::step_choices_from_profile;
pub(crate) use self::choices::stale_step_choices;
pub(crate) use self::suggestions::StepSuggestion;
pub(crate) use self::suggestions::StepSuggestionReport;
pub(crate) use self::suggestions::suggest_step_choices;
pub(crate) use self::suggestions::apply_step_suggestions;
