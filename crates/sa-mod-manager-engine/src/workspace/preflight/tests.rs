//! Tests of the profile preflight, one file per check, and the fixture load orders those files share.

use super::*;

mod readme_conflicts;
mod mod_eligibility;
mod missing_sources;
mod install_roots;
mod winner_rules;
mod deployable_content;
mod online_policy;
mod duplicate_plugins;
mod runtime_requirements;
mod declared_runtimes;
mod game_folder_mods;
mod load_order_rules;
mod content_hazards;

/// Fixture values: the preflight report under judgment is what these name.
const SAMPLE_LOAD_ORDER: i32 = 100;

/// Fixture load orders: the preflight under judgment is what these name.
const FIRST_LOAD_ORDER: i32 = 100;
const SECOND_LOAD_ORDER: i32 = 200;
const THIRD_LOAD_ORDER: i32 = 300;
