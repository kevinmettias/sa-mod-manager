//! Load-order strategy id and policy flags a package selects.

#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: LoadOrderStrategy
pub enum LoadOrderStrategy
{
    FolderPriority,
    Alphabetical,
    None,
    Custom(String),
}

impl LoadOrderStrategy
{
    pub const ALL: [LoadOrderStrategy; 3] = [
        LoadOrderStrategy::FolderPriority,
        LoadOrderStrategy::Alphabetical,
        LoadOrderStrategy::None,
    ];

    pub fn id(&self) -> &str
    {
        return match self
        {
            LoadOrderStrategy::FolderPriority => "profile",
            LoadOrderStrategy::Alphabetical => "alphabetical",
            LoadOrderStrategy::None => "none",
            LoadOrderStrategy::Custom(id) => id.as_str(),
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }
}
