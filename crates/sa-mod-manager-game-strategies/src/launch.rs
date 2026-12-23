//! Launch strategy: how a game is started, selected by the variant's
//! `StrategySelection.launch` id.

/// The launch policy a variant's `StrategySelection.launch` names. Built-in
/// strategies are host-executed; `Custom` names a strategy a package
/// contributes through its `strategies.toml` and plugin operations.
#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: LaunchStrategy
pub enum LaunchStrategy
{
    /// Start the variant's resolved executable directly.
    Exe,
    /// A package-contributed launch strategy executed by a plugin.
    Custom(String),
}

impl LaunchStrategy
{
    /// The built-in strategies; `Custom` ids come from package data.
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
