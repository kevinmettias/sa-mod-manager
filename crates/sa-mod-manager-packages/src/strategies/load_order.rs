//! Load-order strategy id and policy flags a package selects.

#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: LoadOrderStrategy
pub enum LoadOrderStrategy
{
    ModLoaderPriority,
    AsiAlpha,
    None,
    Custom(String),
}

impl LoadOrderStrategy
{
    pub const ALL: [LoadOrderStrategy; 3] = [
        LoadOrderStrategy::ModLoaderPriority,
        LoadOrderStrategy::AsiAlpha,
        LoadOrderStrategy::None,
    ];

    pub fn id(&self) -> &str
    {
        return match self
        {
            LoadOrderStrategy::ModLoaderPriority => "modloader-priority", // domain-vocabulary: allow: built-in game strategy id kept stable for package data
            LoadOrderStrategy::AsiAlpha => "asi-alpha",
            LoadOrderStrategy::None => "none",
            LoadOrderStrategy::Custom(id) => id.as_str(),
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }

    pub fn policy_id(&self) -> &str
    {
        return match self
        {
            LoadOrderStrategy::ModLoaderPriority => "profile",
            LoadOrderStrategy::AsiAlpha => "alphabetical",
            LoadOrderStrategy::None => "none",
            LoadOrderStrategy::Custom(id) => id.as_str(),
        };
    }
}
