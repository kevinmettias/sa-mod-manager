//! The discovered install model: an install, its launchable variants and the strategy ids each variant selects.

use super::{Serialize, GameAdapterId};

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
    /// The strategies an adapter's variants select. This is the one table
    /// discovery reports and execution resolves, so the two cannot drift.
    pub(crate) fn for_adapter(adapter: GameAdapterId) -> Self
    {
        let mut selection = match adapter
        {
            GameAdapterId::GtaSa => Self::sa(),
            GameAdapterId::GtaIv => Self::gta_iv(),
            GameAdapterId::GtaV => Self::gta_v(),
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => Self::saints_row(),
        };
        selection.saves = crate::game_strategies::SavesStrategy::for_adapter(adapter)
            .id()
            .to_string();
        return selection;
    }

    fn sa() -> Self
    {
        return Self {
            placement: crate::game_strategies::PlacementStrategy::ModLoader.id().to_string(),
            deployment: "copy".to_string(),
            load_order: "modloader-priority".to_string(),
            conflict: "modloader-virtual".to_string(),
            launch: "exe".to_string(),
            saves: "gta-sa".to_string(),
            bootstrap: "gta-sa".to_string(),
        };
    }

    fn gta_iv() -> Self
    {
        return Self {
            placement: crate::game_strategies::PlacementStrategy::GtaIvLoose.id().to_string(),
            deployment: "copy".to_string(),
            load_order: "asi-alpha".to_string(),
            conflict: "path".to_string(),
            launch: "exe".to_string(),
            saves: "gta-iv".to_string(),
            bootstrap: "gta-iv".to_string(),
        };
    }

    fn saints_row() -> Self
    {
        return Self {
            placement: crate::game_strategies::PlacementStrategy::SaintsRowLoose.id().to_string(),
            deployment: "copy".to_string(),
            load_order: "none".to_string(),
            conflict: "path".to_string(),
            launch: "exe".to_string(),
            saves: "saints-row".to_string(),
            bootstrap: "saints-row".to_string(),
        };
    }

    fn gta_v() -> Self
    {
        return Self {
            placement: crate::game_strategies::PlacementStrategy::GtaVLoose.id().to_string(),
            deployment: "copy".to_string(),
            load_order: "asi-alpha".to_string(),
            conflict: "path".to_string(),
            launch: "exe".to_string(),
            saves: "gta-v".to_string(),
            bootstrap: "gta-v".to_string(),
        };
    }
}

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
    pub(crate) adapter: GameAdapterId,
    pub(crate) display_name: String,
    pub(crate) root: String,
    pub(crate) variants: Vec<GameVariant>,
    pub(crate) evidence: Vec<String>,
}
