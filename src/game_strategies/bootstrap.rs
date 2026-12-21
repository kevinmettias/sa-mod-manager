//! Bootstrap strategy id re-exported from the strategies crate.

#[cfg(feature = "game-strategies")]
pub(crate) use sa_mod_manager_game_strategies::BootstrapStrategy;

#[cfg(not(feature = "game-strategies"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// strategy-selection-type: BootstrapStrategy
pub(crate) enum BootstrapStrategy
{
    VerificationRules,
}

#[cfg(not(feature = "game-strategies"))]
impl BootstrapStrategy
{
    pub(crate) const ALL: [BootstrapStrategy; 1] = [BootstrapStrategy::VerificationRules];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            BootstrapStrategy::VerificationRules => "verification-rules",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }
}
