use crate::prelude::*;

pub(crate) struct CandidateDetection<'a>
{
    pub(crate) path: &'a str,
    pub(crate) lower: &'a str,
    pub(crate) parts: &'a [&'a str],
    pub(crate) original_parts: &'a [&'a str],
    pub(crate) size: u64,
    /// Target adapter, when a game install is known. Some directory names are
    /// only game trees for one game family (SA's top-level `data/`).
    pub(crate) adapter: Option<GameAdapterId>,
    /// Compatibility/content rules a loaded package declares; drives loose
    /// override, tool-step and game-directory detection when present.
    pub(crate) compatibility: Option<&'a crate::capabilities::package_store::CompatibilitySpec>,
    /// Whether the resolved game uses ModLoader runtime mechanics, from its
    /// loaded package metadata or compiled adapter fallback.
    pub(crate) uses_modloader_runtime: bool,
}
