//! Conflict strategy id and policy flags a package selects.

#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: ConflictStrategy
pub enum ConflictStrategy
{
    ResourceIdentity,
    Path,
    Custom(String),
}

impl ConflictStrategy
{
    pub const ALL: [ConflictStrategy; 2] =
        [ConflictStrategy::ResourceIdentity, ConflictStrategy::Path];

    pub fn id(&self) -> &str
    {
        return match self
        {
            ConflictStrategy::ResourceIdentity => "resource-identity",
            ConflictStrategy::Path => "path",
            ConflictStrategy::Custom(id) => id.as_str(),
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }

    pub fn merges_game_resources(&self) -> bool
    {
        return matches!(self, ConflictStrategy::ResourceIdentity);
    }
}
