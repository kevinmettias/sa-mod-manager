//! Bootstrap strategy id a package selects.

#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: BootstrapStrategy
pub(crate) enum BootstrapStrategy
{
    VerificationRules,
    Custom(String),
}

impl BootstrapStrategy
{
    pub(crate) const ALL: [BootstrapStrategy; 1] = [BootstrapStrategy::VerificationRules];

    pub(crate) fn id(&self) -> &str
    {
        return match self
        {
            BootstrapStrategy::VerificationRules => "verification-rules",
            BootstrapStrategy::Custom(id) => id.as_str(),
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.iter().find(|strategy| strategy.id() == id).cloned();
    }
}
