//! What came of the last action of each panel.

use crate::prelude::{CowVerifyReport, PreflightOutcome, RunPlan};

/// What each panel shows after its last action: the Steam launch prompt, the check of
/// the isolated copy, preflight, save reconstruction, baseline, and what a run would do.
pub(crate) struct PanelSummaries
{
    /// Last Steam launch-prompt install/status message shown on the Game page.
    pub(crate) steam_intercept: Option<String>,
    /// The last check of the files of the isolated copy.
    pub(crate) environment_verify: Option<CowVerifyReport>,
    /// Last preflight result, shown in the Play panel.
    pub(crate) preflight: Option<PreflightOutcome>,
    /// Last save-reconstruction result, shown in the Saves panel.
    pub(crate) reconstruction: Option<String>,
    /// Last baseline create/diff result, shown in Health.
    pub(crate) baseline: Option<String>,
    /// Last plan-run preview, shown in the Play panel.
    pub(crate) run_plan: Option<RunPlan>,
}
