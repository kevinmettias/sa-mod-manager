//! Conflict strategy id and policy flags a package selects.

#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: ConflictStrategy
pub(crate) enum ConflictStrategy
{
    ModLoaderVirtual,
    Path,
    Custom(String),
}

impl ConflictStrategy
{
    pub(crate) const ALL: [ConflictStrategy; 2] =
        [ConflictStrategy::ModLoaderVirtual, ConflictStrategy::Path];

    pub(crate) fn id(&self) -> &str
    {
        return match self
        {
            ConflictStrategy::ModLoaderVirtual => "modloader-virtual", // domain-vocabulary: allow: built-in game strategy id kept stable for package data
            ConflictStrategy::Path => "path",
            ConflictStrategy::Custom(id) => id.as_str(),
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }

    pub(crate) fn merges_game_resources(&self) -> bool
    {
        return matches!(self, ConflictStrategy::ModLoaderVirtual);
    }
}
