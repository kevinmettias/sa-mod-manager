//! Install instructions proposed from a mod's readme, with their review state.

use super::fmt;

#[derive(Clone)]
pub(crate) struct ReadmeProposal
{
    pub(crate) action: String,
    pub(crate) proposed_install: String,
    pub(crate) evidence: String,
    pub(crate) source_readme: String,
    pub(crate) line_number: usize,
    pub(crate) confidence: f32,
    pub(crate) review_state: ReadmeProposalState,
    pub(crate) normalized_text: String,
    pub(crate) reasons: Vec<String>,
    /// Raw source/target the instruction referenced, retained so a Copy proposal
    /// can be promoted into a mod-config install root on demand.
    pub(crate) source: Option<String>,
    pub(crate) target: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadmeProposalState
{
    AutoSelected,
    NeedsReview,
    WarningOnly,
}

impl fmt::Display for ReadmeProposalState
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            ReadmeProposalState::AutoSelected => write!(f, "auto-selected"),
            ReadmeProposalState::NeedsReview => write!(f, "needs review"),
            ReadmeProposalState::WarningOnly => write!(f, "warning only"),
        };
    }
}
