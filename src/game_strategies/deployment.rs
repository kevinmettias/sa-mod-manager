//! Deployment strategy: how a run puts files into the game folder, selected
//! by the variant's `StrategySelection.deployment` id.

#[cfg(test)]
use crate::game::GameAdapterId;

/// The deployment policy a variant's `StrategySelection.deployment` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeploymentStrategy
{
    /// Journaled copy with backup and rollback.
    Copy,
}

impl DeploymentStrategy
{
    pub(crate) const ALL: [DeploymentStrategy; 1] = [DeploymentStrategy::Copy];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            DeploymentStrategy::Copy => "copy",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }

    /// Whether this strategy is the journaled copy materialization implements.
    pub(crate) fn supports_copy_materialization(self) -> bool
    {
        return matches!(self, DeploymentStrategy::Copy);
    }
}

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
