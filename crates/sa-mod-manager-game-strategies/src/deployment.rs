//! Deployment strategy: how a run puts files into the game folder, selected
//! by the variant's `StrategySelection.deployment` id.

/// The deployment policy a variant's `StrategySelection.deployment` names.
/// Built-in strategies are host-executed; `Custom` names a strategy a package
/// contributes through its `strategies.toml` and plugin operations.
#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: DeploymentStrategy
pub enum DeploymentStrategy
{
    /// Journaled copy with backup and rollback.
    Copy,
    /// Journaled hardlink into the game folder, falling back to copy when the
    /// filesystem cannot hardlink.
    Link,
    /// Read-only VFS overlay through the host's virtual-filesystem provider
    /// instead of writing into the game folder.
    Overlay,
    /// A package-contributed deployment strategy executed by a plugin.
    Custom(String),
}

impl DeploymentStrategy
{
    /// The built-in strategies; `Custom` ids come from package data.
    pub const ALL: [DeploymentStrategy; 3] = [
        DeploymentStrategy::Copy,
        DeploymentStrategy::Link,
        DeploymentStrategy::Overlay,
    ];

    pub fn id(&self) -> &str
    {
        return match self
        {
            DeploymentStrategy::Copy => "copy",
            DeploymentStrategy::Link => "link",
            DeploymentStrategy::Overlay => "overlay",
            DeploymentStrategy::Custom(id) => id.as_str(),
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }

    /// Whether this strategy materializes files through the journaled run
    /// path. `Overlay` routes through the VFS overlay engine instead.
    pub fn supports_journaled_materialization(&self) -> bool
    {
        return matches!(
            self,
            DeploymentStrategy::Copy
                | DeploymentStrategy::Link
                | DeploymentStrategy::Custom(_)
        );
    }
}
