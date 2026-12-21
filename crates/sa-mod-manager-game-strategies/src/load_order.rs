//! Load-order strategy: how a game's enabled profile entries are ordered,
//! selected by the variant's `StrategySelection.load_order` id.

/// The load-order policy a variant's `StrategySelection.load_order` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// strategy-selection-type: LoadOrderStrategy
pub enum LoadOrderStrategy
{
    /// ModLoader loads folders by their numeric priority prefix, so the
    /// profile's load order (then id) is the order that runs.
    ModLoaderPriority,
    /// The game's loader walks its plugins folder alphabetically, so entries
    /// are ordered by id.
    AsiAlpha,
    /// No game-specific ordering; the manager's generic profile order applies.
    None,
}

impl LoadOrderStrategy
{
    pub const ALL: [LoadOrderStrategy; 3] = [
        LoadOrderStrategy::ModLoaderPriority,
        LoadOrderStrategy::AsiAlpha,
        LoadOrderStrategy::None,
    ];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            LoadOrderStrategy::ModLoaderPriority => "modloader-priority",
            LoadOrderStrategy::AsiAlpha => "asi-alpha",
            LoadOrderStrategy::None => "none",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }

    /// The package policy id (`load-order.toml`) this strategy executes as.
    pub fn policy_id(self) -> &'static str
    {
        return match self
        {
            LoadOrderStrategy::ModLoaderPriority => "profile",
            LoadOrderStrategy::AsiAlpha => "alphabetical",
            LoadOrderStrategy::None => "none",
        };
    }
}
