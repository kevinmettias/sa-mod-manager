//! The discovered install model: an install, its launchable variants and the resolved strategy ids each variant executes.

use crate::prelude::{GameId, Serialize};

/// Strategy ids resolved from the same package policy files the host executes
/// (`placement.toml`, `deployment.toml`, `load-order.toml`, `conflicts.toml`,
/// `launch.toml`, `saves.toml`, `bootstrap.toml`). Reporting and execution
/// read one source, so a reported strategy cannot diverge from what runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct StrategySelection
{
    pub(crate) placement: String,
    pub(crate) deployment: String,
    pub(crate) load_order: String,
    pub(crate) conflict: String,
    pub(crate) launch: String,
    pub(crate) saves: String,
    pub(crate) bootstrap: String,
}

impl StrategySelection
{
    /// The strategy ids a loaded package resolves for its game's variants,
    /// derived from the capability specs execution uses.
    pub(crate) fn for_package(
        package: &crate::capabilities::package_store::LoadedPackage,
    ) -> Self
    {
        let placement = package
            .placement
            .as_ref()
            .and_then(|spec| spec.strategy.as_ref())
            .map(|strategy| strategy.id().to_string())
            .unwrap_or_default();
        let deployment = package
            .deployment
            .as_ref()
            .map(|spec| spec.strategy.id().to_string())
            .unwrap_or_default();
        let load_order = package
            .load_order
            .as_ref()
            .map(|spec| spec.strategy.id().to_string())
            .unwrap_or_default();
        let conflict = package
            .conflicts
            .as_ref()
            .map(|spec| spec.strategy.id().to_string())
            .unwrap_or_default();
        let launch = package
            .launch
            .as_ref()
            .and_then(|spec| spec.strategy.as_ref())
            .map(|strategy| strategy.id().to_string())
            .unwrap_or_default();
        let saves = package
            .saves
            .as_ref()
            .and_then(|spec| spec.strategy.as_ref())
            .map(|strategy| strategy.id().to_string())
            .unwrap_or_default();
        let bootstrap = package
            .bootstrap
            .as_ref()
            .and_then(|spec| spec.strategy.as_ref())
            .map(|strategy| strategy.id().to_string())
            .unwrap_or_default();
        return Self {
            placement,
            deployment,
            load_order,
            conflict,
            launch,
            saves,
            bootstrap,
        };
    }
}

/// One launchable configuration inside an install (a game, its episodes or a specific
/// game build). Profiles are scoped to a variant.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct GameVariant
{
    pub(crate) id: String,
    pub(crate) display_name: String,
    pub(crate) executables: Vec<String>,
    pub(crate) episodes: Vec<String>,
    pub(crate) strategies: StrategySelection,
    pub(crate) evidence: Vec<String>,
}

/// A discovered game installation. One install may expose several variants
/// (for example a game and its separately started episodes).
#[derive(Clone, Debug, Serialize)]
pub(crate) struct GameInstall
{
    pub(crate) id: String,
    /// The open game identity this install's package declares.
    pub(crate) adapter: GameId,
    pub(crate) display_name: String,
    pub(crate) root: String,
    /// The program that identified the install, relative to `root`.
    pub(crate) executable: String,
    pub(crate) variants: Vec<GameVariant>,
    pub(crate) evidence: Vec<String>,
}
