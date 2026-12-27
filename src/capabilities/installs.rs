//! Game installs as the loaded packages see them: which folder holds which game,
//! and the variants of it that can be started.

mod discovery;
mod model;

pub(crate) use self::discovery::{
    ambiguous_root_error, claiming_games, discover_install_at, discover_installs, matching_installs,
    package_matched_install,
};
#[cfg(test)]
pub(crate) use self::discovery::discover_installs_with_packages;
pub(crate) use self::model::{GameInstall, GameVariant, StrategySelection};
