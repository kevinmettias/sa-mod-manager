//! The cached content/conflict index for the selected profile, with its overwrite, compatibility and update badges.

use super::{ContentIndex, BTreeMap, ModOverwriteState, GameCompatEvaluation, ContentCategory};

pub(in crate::ui) struct UiContentView
{
    pub(in crate::ui) index: Option<ContentIndex>,
    /// Effective overwrite state per mod (profile winners applied); absent until
    /// the content scan runs.
    pub(in crate::ui) overwrite: Option<BTreeMap<String, ModOverwriteState>>,
    /// Effective game-version compatibility per mod, computed with the content
    /// scan from the currently installed version.
    pub(in crate::ui) game_compat: Option<BTreeMap<String, GameCompatEvaluation>>,
    /// Own and dependency update badges, read from the last `update check`.
    pub(in crate::ui) updates: Option<BTreeMap<String, UiUpdateBadge>>,
    pub(in crate::ui) category: Option<ContentCategory>,
    pub(in crate::ui) search: String,
    pub(in crate::ui) conflicts_only: bool,
}

#[derive(Clone, Debug, Default)]
pub(in crate::ui) struct UiUpdateBadge
{
    pub(in crate::ui) own: bool,
    pub(in crate::ui) latest: Option<String>,
    pub(in crate::ui) dependencies: Vec<String>,
}
