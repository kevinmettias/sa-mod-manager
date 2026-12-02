use crate::prelude::*;

/// A package file the manager must not copy into the game: it has to be
/// applied with an external tool (an IMG/RPF editor, a binary patcher, ...).
/// Recording it keeps a package from importing as "empty" while its real
/// payload silently disappears.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ManualPayload
{
    /// Package-relative path, forward slashes.
    pub(crate) path: String,
    /// External tool that applies it, e.g. `OpenIV`.
    pub(crate) tool: String,
    pub(crate) reason: String,
    /// The readme line that names this payload (with its line number), when the
    /// author documented what the file is or which variant to choose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) readme_evidence: Option<String>,
    /// Sibling installer payloads that are alternatives (one `.oiv` per
    /// version) share this group name; the manager shows them as one choice,
    /// not as steps that must all be applied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) choice_group: Option<String>,
}
