//! The one-line outcome each panel shows after its last action.

/// The one-line outcome each panel shows: analysis, the Steam launch prompt,
/// environment verification, preflight, save reconstruction, baseline, and the
/// plan-run preview.
pub(crate) struct PanelSummaries
{
    pub(crate) analysis: Option<String>,
    /// Last Steam launch-prompt install/status message shown on the Game page.
    pub(crate) steam_intercept: Option<String>,
    pub(crate) environment_verify: Option<String>,
    /// Last preflight result, shown in the Play panel.
    pub(crate) preflight: Option<String>,
    /// Last save-reconstruction result, shown in the Saves panel.
    pub(crate) reconstruction: Option<String>,
    /// Last baseline create/diff result, shown in Health.
    pub(crate) baseline: Option<String>,
    /// Last plan-run preview, shown in the Play panel.
    pub(crate) run_plan: Option<String>,
}
