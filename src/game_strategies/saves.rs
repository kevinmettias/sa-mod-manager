//! Save strategy id re-exported from the strategies crate.

#[cfg(feature = "game-strategies")]
pub(crate) use sa_mod_manager_game_strategies::SaveStrategy;

#[cfg(not(feature = "game-strategies"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// strategy-selection-type: SaveStrategy
pub(crate) enum SaveStrategy
{
    RuleScan,
}

#[cfg(not(feature = "game-strategies"))]
impl SaveStrategy
{
    pub(crate) const ALL: [SaveStrategy; 1] = [SaveStrategy::RuleScan];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            SaveStrategy::RuleScan => "rule-scan",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }
}
