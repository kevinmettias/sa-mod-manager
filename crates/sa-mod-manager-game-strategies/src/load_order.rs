//! Load-order strategy: how a game's enabled profile entries are ordered,
//! selected by the variant's `StrategySelection.load_order` id.

/// The load-order policy a variant's `StrategySelection.load_order` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    /// Map a package's `load-order.toml` policy name to the host strategy
    /// that implements it. `profile` orders by the profile's numeric load
    /// order; `alphabetical` orders by id; `none` selects the no-policy
    /// strategy.
    pub fn from_package_strategy(strategy: &str) -> Self
    {
        return match strategy
        {
            "alphabetical" => LoadOrderStrategy::AsiAlpha,
            "profile" => LoadOrderStrategy::ModLoaderPriority,
            _ => LoadOrderStrategy::None,
        };
    }
}
