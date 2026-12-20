//! Launch strategy: how a game is started, selected by the variant's
//! `StrategySelection.launch` id.

pub(crate) use sa_mod_manager_game_strategies::LaunchStrategy;

#[cfg(test)]
use crate::game::GameAdapterId;

#[cfg(test)]
impl GameAdapterId
{
    /// The launch strategy this adapter's selected
    /// `StrategySelection.launch` names.
    pub(crate) fn launch_strategy(self) -> LaunchStrategy
    {
        let selected = self.strategy_selection().launch;
        return LaunchStrategy::from_id(&selected).unwrap_or_else(|| {
            crate::logging::log_warn!(
                "adapter {} selects unknown launch strategy `{selected}`; using `exe`",
                self.as_str()
            );
            return LaunchStrategy::Exe;
        });
    }
}
