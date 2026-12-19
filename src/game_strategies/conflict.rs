//! Conflict strategy: how a game's loader resolves two mods that provide the
//! same asset, selected by the variant's `StrategySelection.conflict` id.

#[cfg(test)]
use crate::game::GameAdapterId;

/// The conflict policy a variant's `StrategySelection.conflict` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConflictStrategy
{
    /// ModLoader resolves files in per-mod sandbox folders and merges shared
    /// game resources by record; a shared asset in two folders is a merge.
    ModLoaderVirtual,
    /// Copying places files at one path; the higher-priority copy wins.
    Path,
}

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

    /// Whether the loader merges shared game-resource files instead of one
    /// copy winning by path.
    pub(crate) fn merges_game_resources(self) -> bool
    {
        return self == ConflictStrategy::ModLoaderVirtual;
    }
}

#[cfg(test)]
impl GameAdapterId
{
    /// The conflict strategy this adapter's selected
    /// `StrategySelection.conflict` names.
    pub(crate) fn conflict_strategy(self) -> ConflictStrategy
    {
        let selected = self.strategy_selection().conflict;
        return ConflictStrategy::from_id(&selected).unwrap_or_else(|| {
            crate::logging::log_warn!(
                "adapter {} selects unknown conflict strategy `{selected}`; using its default",
                self.as_str()
            );
            return self.default_conflict_strategy();
        });
    }

    fn default_conflict_strategy(self) -> ConflictStrategy
    {
        return match self
        {
            GameAdapterId::GtaSa => ConflictStrategy::ModLoaderVirtual,
            GameAdapterId::GtaIv
            | GameAdapterId::GtaV
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => ConflictStrategy::Path,
        };
    }
}
