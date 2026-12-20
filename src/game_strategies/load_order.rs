//! Load-order strategy: how a game's enabled profile entries are ordered,
//! selected by the variant's `StrategySelection.load_order` id.

pub(crate) use sa_mod_manager_game_strategies::LoadOrderStrategy;

#[cfg(test)]
use crate::game::GameAdapterId;

#[cfg(test)]
impl GameAdapterId
{
    /// The load-order strategy this adapter's selected
    /// `StrategySelection.load_order` names.
    pub(crate) fn load_order_strategy(self) -> LoadOrderStrategy
    {
        let selected = self.strategy_selection().load_order;
        return LoadOrderStrategy::from_id(&selected).unwrap_or_else(|| {
            crate::logging::log_warn!(
                "adapter {} selects unknown load-order strategy `{selected}`; using its default",
                self.as_str()
            );
            return self.default_load_order_strategy();
        });
    }

    fn default_load_order_strategy(self) -> LoadOrderStrategy
    {
        return match self
        {
            GameAdapterId::GtaSa => LoadOrderStrategy::ModLoaderPriority,
            GameAdapterId::GtaIv | GameAdapterId::GtaV => LoadOrderStrategy::AsiAlpha,
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => LoadOrderStrategy::None,
        };
    }
}
