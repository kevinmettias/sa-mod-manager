//! The cached content/conflict index for the selected profile, with its overwrite, compatibility and update badges.

use super::{ContentIndex, BTreeMap, ModOverwriteState, GameCompatEvaluation, ContentCategory};

pub(crate) struct UiContentView
{
    pub(crate) index: Option<ContentIndex>,
    /// Effective overwrite state per mod (profile winners applied); absent until
    /// the content scan runs.
    pub(crate) overwrite: Option<BTreeMap<String, ModOverwriteState>>,
    /// Effective game-version compatibility per mod, computed with the content
    /// scan from the currently installed version.
    pub(crate) game_compat: Option<BTreeMap<String, GameCompatEvaluation>>,
    /// Own and dependency update badges, read from the last `update check`.
    pub(crate) updates: Option<BTreeMap<String, UiUpdateBadge>>,
    pub(crate) category: Option<ContentCategory>,
    pub(crate) search: String,
    pub(crate) conflicts_only: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct UiUpdateBadge
{
    pub(crate) own: bool,
    pub(crate) latest: Option<String>,
    pub(crate) dependencies: Vec<String>,
}
