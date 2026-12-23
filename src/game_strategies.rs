//! Strategy helpers fed by loaded package data: re-exported strategy ids,
//! destination maps, overlay recognition, readme path resolution and loader
//! merge semantics.

mod placement;
mod bootstrap;
mod conflict;
mod deployment;
mod launch;
mod load_order;
mod saves;
mod overlay;
mod readme_path;
mod merge_semantics;

pub(crate) use self::readme_path::{tighten_path_segments, trim_path_tail};
pub(crate) use self::bootstrap::BootstrapStrategy;
pub(crate) use self::conflict::ConflictStrategy;
pub(crate) use self::deployment::DeploymentStrategy;
pub(crate) use self::launch::LaunchStrategy;
pub(crate) use self::merge_semantics::has_game_resource_file_merge_in_folder;
pub(crate) use self::merge_semantics::is_loose_loader_data_file_with;
pub(crate) use self::load_order::LoadOrderStrategy;
pub(crate) use self::placement::{DestinationMap, PlacementStrategy, resolve_custom_placement_with_plugin, resolve_placement};
pub(crate) use self::saves::SaveStrategy;

#[cfg(test)]
mod strategy_boundary_tests;

#[cfg(test)]
mod merge_semantics_tests;

#[cfg(test)]
mod readme_path_tests;
