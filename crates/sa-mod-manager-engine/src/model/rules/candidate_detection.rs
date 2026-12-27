
pub(crate) struct CandidateDetection<'a>
{
    pub path: &'a str,
    pub lower: &'a str,
    pub parts: &'a [&'a str],
    pub(crate) original_parts: &'a [&'a str],
    pub size: u64,
    /// Compatibility/content rules a loaded package declares; drives loose
    /// override, tool-step and game-directory detection when present.
    pub compatibility: Option<&'a crate::capabilities::package_store::CompatibilitySpec>,
    /// Whether the resolved game uses ModLoader runtime mechanics, from its
    /// loaded package metadata.
    pub(crate) uses_modloader_runtime: bool,
    /// Game-folder names the loaded package's placement map declares.
    pub(crate) game_directories: &'a [String],
}
