//! Filter state for the profile mod list and the telemetry view.

use super::ContentCategory;

/// How the profile mod list filters by activation state, mirroring MO2's
/// Checked/Unchecked category shortcuts.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::ui) enum ModStatusFilter
{
    #[default]
    All,
    Enabled,
    Disabled,
}

pub(in crate::ui) struct UiFilters
{
    pub(in crate::ui) telemetry_kind: String,
    pub(in crate::ui) mod_text: String,
    pub(in crate::ui) mod_status: ModStatusFilter,
    pub(in crate::ui) mod_category: Option<ContentCategory>,
    pub(in crate::ui) mod_conflicts: bool,
    pub(in crate::ui) mod_user_category: Option<String>,
}
