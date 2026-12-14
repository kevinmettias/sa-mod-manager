//! Profile-editing state beside the active selection: root-target edits, remix configs, display edits and profile comparison.

use super::{BTreeMap, ProfileConfig, ProfileDiffReport};

/// Profile-editing state that is not the active selection itself: the
/// per-profile install-root target edits, the profile's configs for the remix
/// form, whether the next launch activates the profile, and the display
/// title/description edit buffers.
pub(in crate::ui) struct ProfilePanelState
{
    /// In-progress per-profile install-root target edits, keyed by
    /// `<mod-id>#<root-source>` (mirrors `mod_root_edits`).
    pub(in crate::ui) root_target_edits: BTreeMap<String, String>,
    /// The profile's key=value configs, loaded on request by the remix form.
    pub(in crate::ui) configs: Option<Vec<ProfileConfig>>,
    /// Whether the next UI launch writes the managed ModLoader profile into
    /// `modloader.ini` (equivalent to `prepare-run --activate`).
    pub(in crate::ui) activate: bool,
    /// Edit buffers for the selected profile's display title/description.
    pub(in crate::ui) title_edit: String,
    pub(in crate::ui) description_edit: String,
    pub(in crate::ui) display_loaded_for: String,
    /// Compare-profiles inputs and the last computed diff.
    pub(in crate::ui) compare_left: String,
    pub(in crate::ui) compare_right: String,
    pub(in crate::ui) compare_report: Option<ProfileDiffReport>,
}
