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
}
