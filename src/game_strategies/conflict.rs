//! Conflict strategy id and policy flags re-exported from the strategies crate.

#[cfg(feature = "game-strategies")]
pub(crate) use sa_mod_manager_game_strategies::ConflictStrategy;

#[cfg(not(feature = "game-strategies"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// strategy-selection-type: ConflictStrategy
pub(crate) enum ConflictStrategy
{
    ModLoaderVirtual,
    Path,
}

#[cfg(not(feature = "game-strategies"))]
impl ConflictStrategy
{
    pub(crate) const ALL: [ConflictStrategy; 2] =
        [ConflictStrategy::ModLoaderVirtual, ConflictStrategy::Path];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            ConflictStrategy::ModLoaderVirtual => "modloader-virtual",
            ConflictStrategy::Path => "path",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }

    pub(crate) fn merges_game_resources(self) -> bool
    {
        return self == ConflictStrategy::ModLoaderVirtual;
    }
}
