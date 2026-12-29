//! Profile-editing state beside the active selection: root-target edits, remix configs, display edits and profile comparison.

use super::{BTreeMap, ProfileConfig, ProfileDiffReport};

/// The mods of a profile that were on before all of them were switched.
pub(crate) struct SwitchedMods
{
    pub(crate) profile: String,
    pub(crate) were_on: Vec<String>,
}

/// Profile-editing state that is not the active selection itself: the
/// per-profile install-root target edits, the profile's configs for the remix
/// form, whether the next launch activates the profile, and the display
/// title/description edit buffers.
pub(crate) struct ProfilePanelState
{
    /// In-progress per-profile install-root target edits, keyed by
    /// `<mod-id>#<root-source>` (mirrors `mod_root_edits`).
    pub(crate) root_target_edits: BTreeMap<String, String>,
    /// The profile's key=value configs, loaded on request by the remix form.
    pub(crate) configs: Option<Vec<ProfileConfig>>,
    /// Whether the next UI launch writes the managed ModLoader profile into
    /// `modloader.ini` (equivalent to `prepare-run --activate`).
    pub(crate) activate: bool,
    /// Edit buffers for the selected profile's display title/description.
    pub(crate) title_edit: String,
    pub(crate) description_edit: String,
    pub(crate) display_loaded_for: String,
    /// Steam and the commands take this profile when none is named.
    pub(crate) is_active: bool,
    /// What was on before all mods were switched at once.
    pub(crate) switched: Option<SwitchedMods>,
    /// Compare-profiles inputs and the last computed diff.
    pub(crate) compare_left: String,
    pub(crate) compare_right: String,
    pub(crate) compare_report: Option<ProfileDiffReport>,
}
