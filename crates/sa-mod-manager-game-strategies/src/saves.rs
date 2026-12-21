//! Save strategy: how a run discovers, recognizes and snapshots save files,
//! selected by the variant's `StrategySelection.saves` id.

/// The save policy a variant's `StrategySelection.saves` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// strategy-selection-type: SaveStrategy
pub enum SaveStrategy
{
    /// Discover, recognize and snapshot saves by the package's declared rules
    /// (locations, name patterns, directory flags and snapshot inclusions).
    RuleScan,
}

impl SaveStrategy
{
    pub const ALL: [SaveStrategy; 1] = [SaveStrategy::RuleScan];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            SaveStrategy::RuleScan => "rule-scan",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }
}
