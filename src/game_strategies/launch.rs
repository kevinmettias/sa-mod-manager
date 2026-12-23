//! Launch strategy id and policy flags re-exported from the strategies crate.

#[cfg(feature = "game-strategies")]
pub(crate) use sa_mod_manager_game_strategies::LaunchStrategy;

#[cfg(not(feature = "game-strategies"))]
#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: LaunchStrategy
pub(crate) enum LaunchStrategy
{
    Exe,
    Custom(String),
}

#[cfg(not(feature = "game-strategies"))]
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
