//! Conflict strategy: how a game's loader resolves two mods that provide the
//! same asset, selected by the variant's `StrategySelection.conflict` id.

pub(crate) use sa_mod_manager_game_strategies::ConflictStrategy;

#[cfg(test)]
use crate::game::GameAdapterId;

#[cfg(test)]
impl GameAdapterId
{
    /// The conflict strategy this adapter's selected
    /// `StrategySelection.conflict` names.
    pub(crate) fn conflict_strategy(self) -> ConflictStrategy
    {
        let selected = self.strategy_selection().conflict;
        return ConflictStrategy::from_id(&selected).unwrap_or_else(|| {
            crate::logging::log_warn!(
                "adapter {} selects unknown conflict strategy `{selected}`; using its default",
                self.as_str()
            );
            return self.default_conflict_strategy();
        });
    }

    fn default_conflict_strategy(self) -> ConflictStrategy
    {
        return match self
        {
            GameAdapterId::GtaSa => ConflictStrategy::ModLoaderVirtual,
            GameAdapterId::GtaIv
            | GameAdapterId::GtaV
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => ConflictStrategy::Path,
        };
    }
}
