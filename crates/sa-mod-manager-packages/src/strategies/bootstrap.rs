//! Bootstrap strategy id a package selects.

#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: BootstrapStrategy
pub enum BootstrapStrategy
{
    VerificationRules,
    Custom(String),
}

impl BootstrapStrategy
{
    pub const ALL: [BootstrapStrategy; 1] = [BootstrapStrategy::VerificationRules];

    pub fn id(&self) -> &str
    {
        return match self
        {
            BootstrapStrategy::VerificationRules => "verification-rules",
            BootstrapStrategy::Custom(id) => id.as_str(),
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.iter().find(|strategy| strategy.id() == id).cloned();
    }
}
