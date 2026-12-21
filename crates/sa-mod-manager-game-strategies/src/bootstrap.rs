//! Bootstrap strategy: how a run verifies the game's runtime requirements,
//! selected by the variant's `StrategySelection.bootstrap` id.

/// The bootstrap policy a variant's `StrategySelection.bootstrap` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// strategy-selection-type: BootstrapStrategy
pub enum BootstrapStrategy
{
    /// Verify the package's declared checks, executables and flags.
    VerificationRules,
}

impl BootstrapStrategy
{
    pub const ALL: [BootstrapStrategy; 1] = [BootstrapStrategy::VerificationRules];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            BootstrapStrategy::VerificationRules => "verification-rules",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }
}
