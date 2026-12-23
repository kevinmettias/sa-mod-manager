//! Save strategy: how a run discovers, recognizes and snapshots save files,
//! selected by the variant's `StrategySelection.saves` id.

/// The save policy a variant's `StrategySelection.saves` names. Built-in
/// strategies are host-executed; `Custom` names a strategy a package
/// contributes through its `strategies.toml` and plugin operations.
#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: SaveStrategy
pub enum SaveStrategy
{
    /// Discover, recognize and snapshot saves by the package's declared rules
    /// (locations, name patterns, directory flags and snapshot inclusions).
    RuleScan,
    /// A package-contributed save strategy executed by a plugin.
    Custom(String),
}

impl SaveStrategy
{
    /// The built-in strategies; `Custom` ids come from package data.
    pub const ALL: [SaveStrategy; 1] = [SaveStrategy::RuleScan];

    pub fn id(&self) -> &str
    {
        return match self
        {
            SaveStrategy::RuleScan => "rule-scan",
            SaveStrategy::Custom(id) => id.as_str(),
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.iter().find(|strategy| strategy.id() == id).cloned();
    }
}
