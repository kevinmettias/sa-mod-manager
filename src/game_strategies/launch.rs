//! Launch strategy id and policy flags a package selects.

#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: LaunchStrategy
pub(crate) enum LaunchStrategy
{
    Exe,
    Custom(String),
}

impl LaunchStrategy
{
    pub(crate) const ALL: [LaunchStrategy; 1] = [LaunchStrategy::Exe];

    pub(crate) fn id(&self) -> &str
    {
        return match self
        {
            LaunchStrategy::Exe => "exe",
            LaunchStrategy::Custom(id) => id.as_str(),
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }
}
