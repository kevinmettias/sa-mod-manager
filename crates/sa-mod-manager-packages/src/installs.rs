//! Game installs as the loaded packages see them: which folder holds which game,
//! and the variants of it that can be started.

mod discovery;
mod model;

pub use self::discovery::{
    ambiguous_root_error, claiming_games, discover_install_at, discover_installs, matching_installs,
};
pub(crate) use self::discovery::package_matched_install;
#[cfg(any(test, feature = "test-support"))]
pub use self::discovery::discover_installs_with_packages;
pub use self::model::{GameInstall, GameVariant, StrategySelection};
