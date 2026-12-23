//! Bootstrap strategy: how a run verifies the game's runtime requirements,
//! selected by the variant's `StrategySelection.bootstrap` id.

/// The bootstrap policy a variant's `StrategySelection.bootstrap` names.
/// Built-in strategies are host-executed; `Custom` names a strategy a package
/// contributes through its `strategies.toml` and plugin operations.
#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: BootstrapStrategy
pub enum BootstrapStrategy
{
    /// Verify the package's declared checks, executables and flags.
    VerificationRules,
    /// A package-contributed bootstrap strategy executed by a plugin.
    Custom(String),
}

impl BootstrapStrategy
{
    /// The built-in strategies; `Custom` ids come from package data.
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
