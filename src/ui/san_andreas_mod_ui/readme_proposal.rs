//! Install instructions proposed from a mod's readme, with their review state.

use super::fmt;

#[derive(Clone)]
pub(in crate::ui) struct ReadmeProposal
{
    pub(in crate::ui) action: String,
    pub(in crate::ui) proposed_install: String,
    pub(in crate::ui) evidence: String,
    pub(in crate::ui) source_readme: String,
    pub(in crate::ui) line_number: usize,
    pub(in crate::ui) confidence: f32,
    pub(in crate::ui) review_state: ReadmeProposalState,
    pub(in crate::ui) normalized_text: String,
    pub(in crate::ui) reasons: Vec<String>,
    /// Raw source/target the instruction referenced, retained so a Copy proposal
    /// can be promoted into a mod-config install root on demand.
    pub(in crate::ui) source: Option<String>,
    pub(in crate::ui) target: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ReadmeProposalState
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
