//! Adapter strategies: per-game behavior behind `GameAdapterId` so policy
//! code asks the adapter instead of matching game ids. Target placement and
//! panel guidance, package-content layouts, loader readme phrases, overlay
//! recognition, readme path resolution, save locations/scans/snapshots and
//! loader merge semantics live here; detection vocabulary, adoption,
//! bootstrap checks, runtime logs, content hazards and GTA V DLC guidance are
//! on `GameAdapterId` in `game.rs`.

mod placement;
mod conflict;
mod deployment;
mod launch;
mod load_order;
mod package_content;
#[cfg(test)]
mod loader_readme_phrases;
mod overlay;
mod readme_path;
#[cfg(test)]
mod saves;
mod merge_semantics;

pub(crate) use self::readme_path::{tighten_path_segments, trim_path_tail};
pub(crate) use self::conflict::ConflictStrategy;
pub(crate) use self::deployment::DeploymentStrategy;
pub(crate) use self::launch::LaunchStrategy;
pub(crate) use self::merge_semantics::has_game_resource_file_merge_with;
pub(crate) use self::merge_semantics::is_loose_loader_data_file_with;
pub(crate) use self::load_order::LoadOrderStrategy;
pub(crate) use self::placement::DestinationMap;
#[cfg(test)]
pub(crate) use self::placement::{PlacementStrategy, destination_map_for_root, platform_destination_map_for_root};
#[cfg(test)]
pub(crate) use self::saves::{SaveScanKind, SaveSnapshotKind};
#[cfg(test)]
pub(crate) use self::saves::SavesStrategy;

#[cfg(test)]
mod strategy_boundary_tests;

#[cfg(test)]
mod merge_semantics_tests;

#[cfg(test)]
mod readme_path_tests;
