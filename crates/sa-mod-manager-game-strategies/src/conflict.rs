//! Conflict strategy: how a game's loader resolves two mods that provide the
//! same asset, selected by the variant's `StrategySelection.conflict` id.

/// The conflict policy a variant's `StrategySelection.conflict` names.
/// Built-in strategies are host-executed; `Custom` names a strategy a package
/// contributes through its `strategies.toml` and plugin operations.
#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: ConflictStrategy
pub enum ConflictStrategy
{
    /// ModLoader resolves files in per-mod sandbox folders and merges shared
    /// game resources by record; a shared asset in two folders is a merge.
    ModLoaderVirtual,
    /// Copying places files at one path; the higher-priority copy wins.
    Path,
    /// A package-contributed conflict strategy executed by a plugin.
    Custom(String),
}

impl ConflictStrategy
{
    /// The built-in strategies; `Custom` ids come from package data.
    pub const ALL: [ConflictStrategy; 2] =
        [ConflictStrategy::ModLoaderVirtual, ConflictStrategy::Path];

    pub fn id(&self) -> &str
    {
        return match self
        {
            ConflictStrategy::ModLoaderVirtual => "modloader-virtual",
            ConflictStrategy::Path => "path",
            ConflictStrategy::Custom(id) => id.as_str(),
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }

    /// Whether the loader merges shared game-resource files instead of one
    /// copy winning by path.
    pub fn merges_game_resources(&self) -> bool
    {
        return matches!(self, ConflictStrategy::ModLoaderVirtual);
    }
}
