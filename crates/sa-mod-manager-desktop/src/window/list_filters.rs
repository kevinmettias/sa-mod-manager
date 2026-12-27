//! Filter state for the profile mod list and the telemetry view.

use super::ContentCategory;

/// How the profile mod list filters by activation state, mirroring MO2's
/// Checked/Unchecked category shortcuts.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ModStatusFilter
{
    #[default]
    All,
    Enabled,
    Disabled,
}

pub(crate) struct UiFilters
{
    pub(crate) telemetry_kind: String,
    pub(crate) mod_text: String,
    pub(crate) mod_status: ModStatusFilter,
    pub(crate) mod_category: Option<ContentCategory>,
    pub(crate) mod_conflicts: bool,
    pub(crate) mod_user_category: Option<String>,
}
