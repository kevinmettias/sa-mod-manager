use crate::prelude::*;

mod install;
mod discovery;
mod catalog_policy;
mod content_guidance;
mod unknown_folder_placement;
mod foreign_content;
mod resolution;

pub(crate) use self::install::{GameInstall, GameVariant, StrategySelection};
pub(crate) use self::discovery::{discover_install_at, discover_installs, install_root_for, platform_packages};
pub(crate) use self::resolution::{
    ExternalInstall, ExternalVariant, GameContext, GameResolution, shared_readme_runtime_steps,
    shared_readme_source_hints,
    discover_external_installs,
    external_bootstrap_spec_for_root, external_component_rules_for_root,
    external_diagnostics_spec_for_root, external_install_for_root,
    external_save_spec_for_root, game_root_is_recognized, game_root_is_recognized_with_packages, ensure_unambiguous_root,
    resolve_game_at, resolve_game_id,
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
