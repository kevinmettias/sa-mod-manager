//! Load-order strategy: how a game's enabled profile entries are ordered,
//! selected by the variant's `StrategySelection.load_order` id.

#[cfg(test)]
use crate::game::GameAdapterId;

/// The load-order policy a variant's `StrategySelection.load_order` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoadOrderStrategy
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

    /// Map a package's `load-order.toml` policy name to the host strategy
    /// that implements it. `profile` orders by the profile's numeric load
    /// order; `alphabetical` orders by id; `none` selects the no-policy
    /// strategy.
    pub(crate) fn from_package_strategy(strategy: &str) -> Self
    {
        return match strategy
        {
            "alphabetical" => LoadOrderStrategy::AsiAlpha,
            "profile" => LoadOrderStrategy::ModLoaderPriority,
            _ => LoadOrderStrategy::None,
        };
    }
}

#[cfg(test)]
impl GameAdapterId
{
    /// The load-order strategy this adapter's selected
    /// `StrategySelection.load_order` names.
    pub(crate) fn load_order_strategy(self) -> LoadOrderStrategy
    {
        let selected = self.strategy_selection().load_order;
        return LoadOrderStrategy::from_id(&selected).unwrap_or_else(|| {
            crate::logging::log_warn!(
                "adapter {} selects unknown load-order strategy `{selected}`; using its default",
                self.as_str()
            );
            return self.default_load_order_strategy();
        });
    }

    fn default_load_order_strategy(self) -> LoadOrderStrategy
    {
        return match self
        {
            GameAdapterId::GtaSa => LoadOrderStrategy::ModLoaderPriority,
            GameAdapterId::GtaIv | GameAdapterId::GtaV => LoadOrderStrategy::AsiAlpha,
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => LoadOrderStrategy::None,
        };
    }
}
