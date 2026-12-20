//! The discovered install model: an install, its launchable variants and the strategy ids each variant selects.

use super::{Serialize, GameId};
#[cfg(test)]
use super::GameAdapterId;

/// Strategy ids selected for a variant. Ids are intentionally strings at this
/// boundary: the registry resolves them to implementations, and profiles can
/// override individual fields without recompiling.
#[derive(Clone, Debug, Serialize)]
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
    fn empty() -> Self
    {
        return Self {
            placement: String::new(),
            deployment: String::new(),
            load_order: String::new(),
            conflict: String::new(),
            launch: String::new(),
            saves: String::new(),
            bootstrap: String::new(),
        };
    }

    /// The strategy ids a loaded package selects for its game's variants.
    pub(crate) fn for_package(
        package: &crate::capabilities::package_store::LoadedPackage,
    ) -> Self
    {
        let Some(ids) = package
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.strategies.as_ref())
        else
        {
            return Self::empty();
        };
        return Self {
            placement: ids.placement.clone(),
            deployment: ids.deployment.clone(),
            load_order: ids.load_order.clone(),
            conflict: ids.conflict.clone(),
            launch: ids.launch.clone(),
            saves: ids.saves.clone(),
            bootstrap: ids.bootstrap.clone(),
        };
    }

    /// The strategy ids the loaded package selects for this adapter's
    /// variants. With no package loaded, every id is empty rather than a
    /// compiled fallback.
    #[cfg(test)]
    pub(crate) fn for_adapter(adapter: GameAdapterId) -> Self
    {
        let Some(ids) = crate::game::strategy_ids_for_adapter(adapter) else
        {
            return Self::empty();
        };
        return Self {
            placement: ids.placement,
            deployment: ids.deployment,
            load_order: ids.load_order,
            conflict: ids.conflict,
            launch: ids.launch,
            saves: ids.saves,
            bootstrap: ids.bootstrap,
        };
    }
}

#[cfg(test)]
impl GameAdapterId
{
    /// The strategy selection this adapter's variants report and execution
    /// resolves. Variants of one adapter select the same strategies today.
    pub(crate) fn strategy_selection(self) -> StrategySelection
    {
        return StrategySelection::for_adapter(self);
    }
}

/// One launchable configuration inside an install (IV vs EFLC vs a specific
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
/// (for example GTA IV CE and its EFLC episode data).
#[derive(Clone, Debug, Serialize)]
pub(crate) struct GameInstall
{
    pub(crate) id: String,
    /// The open game identity this install's compiled package declares.
    pub(crate) adapter: GameId,
    pub(crate) display_name: String,
    pub(crate) root: String,
    pub(crate) variants: Vec<GameVariant>,
    pub(crate) evidence: Vec<String>,
}
