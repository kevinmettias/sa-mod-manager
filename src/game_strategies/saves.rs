//! Save strategy id re-exported from the strategies crate.

#[cfg(feature = "game-strategies")]
pub(crate) use sa_mod_manager_game_strategies::SaveStrategy;

#[cfg(not(feature = "game-strategies"))]
#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: SaveStrategy
pub(crate) enum SaveStrategy
{
    RuleScan,
    Custom(String),
}

#[cfg(not(feature = "game-strategies"))]
impl SaveStrategy
{
    pub(crate) const ALL: [SaveStrategy; 1] = [SaveStrategy::RuleScan];

    pub(crate) fn id(&self) -> &str
    {
        return match self
        {
            SaveStrategy::RuleScan => "rule-scan",
            SaveStrategy::Custom(id) => id.as_str(),
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.iter().find(|strategy| strategy.id() == id).cloned();
    }
}
