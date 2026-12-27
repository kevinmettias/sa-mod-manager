use crate::prelude::*;

mod install_root;
mod catalog_policy;
mod content_guidance;
mod unknown_folder_placement;
mod foreign_content;
mod resolution;

pub(crate) use self::install_root::install_root_for;
pub(crate) use crate::capabilities::installs::{
    GameInstall, GameVariant, discover_install_at, discover_installs,
};
#[cfg(test)]
pub(crate) use crate::capabilities::installs::{StrategySelection, discover_installs_with_packages};
pub(crate) use self::resolution::{
    GameContext, GameResolution, component_rules_for_root, ensure_unambiguous_root,
    game_root_is_recognized, game_root_is_recognized_with_packages, resolve_game_at, resolve_game_id,
    save_spec_for_root,
};
pub(crate) use self::catalog_policy::is_compat_rule_applicable;
pub(crate) use self::unknown_folder_placement::SourceShape;
pub(crate) use self::foreign_content::refuse_content_for_another_game;

pub(crate) use crate::game_strategies::{
    BootstrapStrategy, ConflictStrategy, DeploymentStrategy, DestinationMap, LaunchStrategy,
    LoadOrderStrategy, PlacementStrategy, SaveStrategy, resolve_placement,
};

#[cfg(test)]
mod tests;
