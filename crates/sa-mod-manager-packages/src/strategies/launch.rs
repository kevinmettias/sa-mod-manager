//! Launch strategy id and policy flags a package selects.

#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: LaunchStrategy
pub enum LaunchStrategy
{
    Exe,
    Custom(String),
}

impl LaunchStrategy
{
    pub const ALL: [LaunchStrategy; 1] = [LaunchStrategy::Exe];

    pub fn id(&self) -> &str
    {
        return match self
        {
            LaunchStrategy::Exe => "exe",
            LaunchStrategy::Custom(id) => id.as_str(),
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }
}
