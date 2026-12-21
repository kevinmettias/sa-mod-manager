//! Load-order strategy id and policy flags re-exported from the strategies crate.

#[cfg(feature = "game-strategies")]
pub(crate) use sa_mod_manager_game_strategies::LoadOrderStrategy;

#[cfg(not(feature = "game-strategies"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// strategy-selection-type: LoadOrderStrategy
pub(crate) enum LoadOrderStrategy
{
    ModLoaderPriority,
    AsiAlpha,
    None,
}

#[cfg(not(feature = "game-strategies"))]
impl LoadOrderStrategy
{
    pub(crate) const ALL: [LoadOrderStrategy; 3] = [
        LoadOrderStrategy::ModLoaderPriority,
        LoadOrderStrategy::AsiAlpha,
        LoadOrderStrategy::None,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            LoadOrderStrategy::ModLoaderPriority => "modloader-priority",
            LoadOrderStrategy::AsiAlpha => "asi-alpha",
            LoadOrderStrategy::None => "none",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }

    pub(crate) fn policy_id(self) -> &'static str
    {
        return match self
        {
            LoadOrderStrategy::ModLoaderPriority => "profile",
            LoadOrderStrategy::AsiAlpha => "alphabetical",
            LoadOrderStrategy::None => "none",
        };
    }
}
