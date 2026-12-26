//! Tests of preparing, materializing and cleaning up a run, grouped by the stage they exercise.

mod fixtures;
mod prepare_run;
mod materialization;
mod mod_copy;
mod profile_patches;
mod winner_claims;
mod cleanup;
mod deployment_plan;
mod modloader_priorities;
mod modloader_ignore_lists;
mod modloader_managed_profile;
mod declared_loader_folder;

use self::fixtures::{
    FIRST_LOAD_ORDER, PAIR_WINDOW, SECOND_LOAD_ORDER, THIRD_LOAD_ORDER, TestModConfigRoot, TestModState,
    remove_directory_if_exists, single_payload_mod, test_profile_entry, test_root, write_profile_entries,
    write_test_mod_config,
};
