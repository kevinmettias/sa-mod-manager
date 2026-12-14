//! The one-line outcome each panel shows after its last action.

/// The one-line outcome each panel shows: analysis, the Steam launch prompt,
/// environment verification, preflight, save reconstruction, baseline, and the
/// plan-run preview.
pub(in crate::ui) struct PanelSummaries
{
    pub(in crate::ui) analysis: Option<String>,
    /// Last Steam launch-prompt install/status message shown on the Game page.
    pub(in crate::ui) steam_intercept: Option<String>,
    pub(in crate::ui) environment_verify: Option<String>,
    /// Last preflight result, shown in the Play panel.
    pub(in crate::ui) preflight: Option<String>,
    /// Last save-reconstruction result, shown in the Saves panel.
    pub(in crate::ui) reconstruction: Option<String>,
    /// Last baseline create/diff result, shown in Health.
    pub(in crate::ui) baseline: Option<String>,
    /// Last plan-run preview, shown in the Play panel.
    pub(in crate::ui) run_plan: Option<String>,
}
