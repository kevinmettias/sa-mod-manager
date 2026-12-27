//! Save strategy id a package selects.

#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: SaveStrategy
pub enum SaveStrategy
{
    RuleScan,
    Custom(String),
}

impl SaveStrategy
{
    pub const ALL: [SaveStrategy; 1] = [SaveStrategy::RuleScan];

    pub fn id(&self) -> &str
    {
        return match self
        {
            SaveStrategy::RuleScan => "rule-scan",
            SaveStrategy::Custom(id) => id.as_str(),
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.iter().find(|strategy| strategy.id() == id).cloned();
    }
}
