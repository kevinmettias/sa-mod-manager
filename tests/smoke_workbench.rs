//! Workbench smoke tests: load order, config files, declared dependencies, profile
//! patches, refusals, readme order, presets, compose, foreign state and dev links.

mod harness;

#[path = "smoke_workbench/load_order_lists.rs"]
mod load_order_lists;
#[path = "smoke_workbench/config_listing.rs"]
mod config_listing;
#[path = "smoke_workbench/declared_dependencies.rs"]
mod declared_dependencies;
#[path = "smoke_workbench/profile_patches.rs"]
mod profile_patches;
#[path = "smoke_workbench/profile_online_policy.rs"]
mod profile_online_policy;
#[path = "smoke_workbench/import_refusals.rs"]
mod import_refusals;
#[path = "smoke_workbench/load_order_rules.rs"]
mod load_order_rules;
#[path = "smoke_workbench/compose.rs"]
mod compose;
#[path = "smoke_workbench/foreign_state.rs"]
mod foreign_state;
#[path = "smoke_workbench/dev_link.rs"]
mod dev_link;
#[path = "smoke_workbench/package_repair.rs"]
mod package_repair;
#[path = "smoke_workbench/dry_run_refusals.rs"]
mod dry_run_refusals;
#[path = "smoke_workbench/manager_config.rs"]
mod manager_config;
#[path = "smoke_workbench/img_replace.rs"]
mod img_replace;

use harness::*;
