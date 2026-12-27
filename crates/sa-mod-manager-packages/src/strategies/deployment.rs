//! Deployment strategy id and policy flags a package selects.

#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: DeploymentStrategy
pub enum DeploymentStrategy
{
    Copy,
    Link,
    Overlay,
    Custom(String),
}

impl DeploymentStrategy
{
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
