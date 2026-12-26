//! Deployment strategy id and policy flags a package selects.

#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: DeploymentStrategy
pub(crate) enum DeploymentStrategy
{
    Copy,
    Link,
    Overlay,
    Custom(String),
}

impl DeploymentStrategy
{
    pub(crate) const ALL: [DeploymentStrategy; 3] = [
        DeploymentStrategy::Copy,
        DeploymentStrategy::Link,
        DeploymentStrategy::Overlay,
    ];

    pub(crate) fn id(&self) -> &str
    {
        return match self
        {
            DeploymentStrategy::Copy => "copy",
            DeploymentStrategy::Link => "link",
            DeploymentStrategy::Overlay => "overlay",
            DeploymentStrategy::Custom(id) => id.as_str(),
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }

    pub(crate) fn supports_journaled_materialization(&self) -> bool
    {
        return matches!(
            self,
            DeploymentStrategy::Copy
                | DeploymentStrategy::Link
                | DeploymentStrategy::Custom(_)
        );
    }
}
