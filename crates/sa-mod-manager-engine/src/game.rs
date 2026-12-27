use crate::prelude::*;

mod install_root;
mod catalog_policy;
mod content_guidance;
mod unknown_folder_placement;
mod foreign_content;
mod resolution;

pub use self::install_root::install_root_for;
pub use crate::capabilities::installs::{discover_install_at, discover_installs};
pub use crate::capabilities::installs::{GameInstall, GameVariant};
#[cfg(test)]
pub(crate) use crate::capabilities::installs::{StrategySelection, discover_installs_with_packages};
pub use self::resolution::{
    GameContext, GameResolution, ensure_unambiguous_root, game_root_is_recognized, resolve_game_at,
};
pub(crate) use self::resolution::resolve_game_id;
#[cfg(test)]
pub(crate) use self::resolution::game_root_is_recognized_with_packages;
pub(crate) use self::catalog_policy::is_compat_rule_applicable;
pub(crate) use self::unknown_folder_placement::SourceShape;
pub(crate) use self::foreign_content::refuse_content_for_another_game;

pub(crate) use crate::game_strategies::{
    BootstrapStrategy, ConflictStrategy, DeploymentStrategy, DestinationMap, LaunchStrategy, LoadOrderStrategy,
    PlacementStrategy, SaveStrategy,
};
#[cfg(test)]
pub(crate) use crate::game_strategies::resolve_placement;

#[cfg(test)]
mod tests;
