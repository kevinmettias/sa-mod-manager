//! Deployment strategy: how a run puts files into the game folder, selected
//! by the variant's `StrategySelection.deployment` id.

/// The deployment policy a variant's `StrategySelection.deployment` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// strategy-selection-type: DeploymentStrategy
pub enum DeploymentStrategy
{
    /// Journaled copy with backup and rollback.
    Copy,
}

impl DeploymentStrategy
{
    pub const ALL: [DeploymentStrategy; 1] = [DeploymentStrategy::Copy];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            DeploymentStrategy::Copy => "copy",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }

    /// Whether this strategy is the journaled copy materialization implements.
    pub fn supports_copy_materialization(self) -> bool
    {
        return matches!(self, DeploymentStrategy::Copy);
    }
}
