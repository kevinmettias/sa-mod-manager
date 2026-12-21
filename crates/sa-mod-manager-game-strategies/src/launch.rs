//! Launch strategy: how a game is started, selected by the variant's
//! `StrategySelection.launch` id.

/// The launch policy a variant's `StrategySelection.launch` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// strategy-selection-type: LaunchStrategy
pub enum LaunchStrategy
{
    /// Start the variant's resolved executable directly.
    Exe,
}

impl LaunchStrategy
{
    pub const ALL: [LaunchStrategy; 1] = [LaunchStrategy::Exe];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            LaunchStrategy::Exe => "exe",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }
}
