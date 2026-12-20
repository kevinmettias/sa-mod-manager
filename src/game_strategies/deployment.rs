//! Deployment strategy: how a run puts files into the game folder, selected
//! by the variant's `StrategySelection.deployment` id.

pub(crate) use sa_mod_manager_game_strategies::DeploymentStrategy;

#[cfg(test)]
use crate::game::GameAdapterId;

#[cfg(test)]
impl GameAdapterId
{
    /// The deployment strategy this adapter's selected
    /// `StrategySelection.deployment` names.
    pub(crate) fn deployment_strategy(self) -> DeploymentStrategy
    {
        let selected = self.strategy_selection().deployment;
        return DeploymentStrategy::from_id(&selected).unwrap_or_else(|| {
            crate::logging::log_warn!(
                "adapter {} selects unknown deployment strategy `{selected}`; using `copy`",
                self.as_str()
            );
            return DeploymentStrategy::Copy;
        });
    }
}
